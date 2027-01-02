use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const CD_FRAMES_PER_SECOND: u64 = 75;
const CD_SECONDS_PER_MINUTE: u64 = 60;
const CD_FRAMES_PER_MINUTE: u64 = CD_FRAMES_PER_SECOND * CD_SECONDS_PER_MINUTE;
const CD_STANDARD_SAMPLE_RATE: u32 = 44_100;
const CD_MIN_TRACK_FRAMES: u64 = 300;
const CD_MIN_INITIAL_PREGAP_FRAMES: u64 = 150;
const CD_MAX_STANDARD_FRAMES: u64 = 80 * CD_FRAMES_PER_MINUTE;
const CMX3600_MAX_EVENT_NUMBER: u16 = 999;
const CMX3600_MAX_REEL_LEN: usize = 8;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExportSpecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidCdTimecode {
        minutes: u32,
        seconds: u8,
        frames: u8,
    },
    InvalidTimecodeFormat {
        raw: String,
    },
    InvalidSmpteTimecode {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        drop_frame: bool,
    },
    DropFrameNotSupported {
        frame_rate_label: &'static str,
    },
    InvalidMarkerTimeOrder {
        marker_id: String,
        start_sample: u64,
        end_sample: u64,
    },
    DuplicateMarkerId {
        marker_id: String,
    },
    EmptyMarkerCollection,
    InvalidTextField {
        field: String,
        reason: String,
    },
    InvalidCatalogNumber {
        catalog: String,
    },
    InvalidIsrcCode {
        isrc: String,
    },
    InvalidTrackNumber {
        track_number: u8,
    },
    InvalidIndexNumber {
        index_number: u8,
    },
    MissingIndexOne {
        track_number: u8,
    },
    InvalidIndexOrder {
        track_number: u8,
        index_number: u8,
    },
    InvalidPreGapOrder {
        track_number: u8,
    },
    DuplicateTrackNumber {
        track_number: u8,
    },
    DuplicateIndexNumber {
        track_number: u8,
        index_number: u8,
    },
    EmptyCueSheet,
    CueExceedsDiscCapacity {
        total_frames: u64,
        capacity_frames: u64,
    },
    TrackTooShort {
        track_number: u8,
        duration_frames: u64,
        min_frames: u64,
    },
    InvalidEventNumber {
        event_number: u16,
    },
    DuplicateEventNumber {
        event_number: u16,
    },
    EventNumberNotAscending {
        previous: u16,
        current: u16,
    },
    InvalidReelName {
        event_number: u16,
        reel_name: String,
        reason: String,
    },
    InvalidEditDuration {
        event_number: u16,
        reason: String,
    },
    InvalidTransition {
        event_number: u16,
        reason: String,
    },
    InvalidWipeCode {
        event_number: u16,
        code: u16,
    },
    DurationMismatch {
        event_number: u16,
        source_frames: u64,
        record_frames: u64,
    },
    FcmMismatch {
        event_number: u16,
        expected_drop_frame: bool,
        actual_drop_frame: bool,
    },
    RecordOverlap {
        previous_event: u16,
        current_event: u16,
        track_key: String,
    },
    EmptyEdlDocument,
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for ExportSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{} Hz（必须大于 0）", sample_rate_hz)
            }
            Self::InvalidCdTimecode {
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "CD 红皮书时间码非法：{:02}:{:02}:{:02}（秒须小于 60，帧须小于 75）",
                    minutes, seconds, frames
                )
            }
            Self::InvalidTimecodeFormat { raw } => {
                write!(f, "时间码字符串格式无效：{}", raw)
            }
            Self::InvalidSmpteTimecode {
                hours,
                minutes,
                seconds,
                frames,
                drop_frame,
            } => {
                let sep = if *drop_frame { ";" } else { ":" };
                write!(
                    f,
                    "SMPTE 时间码非法：{:02}:{:02}:{:02}{}{:02}",
                    hours, minutes, seconds, sep, frames
                )
            }
            Self::DropFrameNotSupported { frame_rate_label } => {
                write!(f, "帧率 {} 不支持丢帧时间码模式", frame_rate_label)
            }
            Self::InvalidMarkerTimeOrder {
                marker_id,
                start_sample,
                end_sample,
            } => {
                write!(
                    f,
                    "标记点 {} 时间区间非法：起始采样 {} 大于结束采样 {}",
                    marker_id, start_sample, end_sample
                )
            }
            Self::DuplicateMarkerId { marker_id } => {
                write!(f, "存在重复的标记点编号：{}", marker_id)
            }
            Self::EmptyMarkerCollection => write!(f, "标记点集合为空，无法生成导出内容"),
            Self::InvalidTextField { field, reason } => {
                write!(f, "文本字段 {} 非法：{}", field, reason)
            }
            Self::InvalidCatalogNumber { catalog } => {
                write!(f, "MCN/CATALOG 编号非法：{}（必须为 13 位数字）", catalog)
            }
            Self::InvalidIsrcCode { isrc } => {
                write!(f, "ISRC 编码非法：{}（必须为 12 位字母数字标准格式）", isrc)
            }
            Self::InvalidTrackNumber { track_number } => {
                write!(f, "音轨编号非法：{}（范围须为 1 至 99）", track_number)
            }
            Self::InvalidIndexNumber { index_number } => {
                write!(f, "索引编号非法：{}（范围须为 0 至 99）", index_number)
            }
            Self::MissingIndexOne { track_number } => {
                write!(f, "音轨 {:02} 缺少必需的 INDEX 01 起始索引", track_number)
            }
            Self::InvalidIndexOrder {
                track_number,
                index_number,
            } => {
                write!(
                    f,
                    "音轨 {:02} 的 INDEX {:02} 时间码未保持单调递增",
                    track_number, index_number
                )
            }
            Self::InvalidPreGapOrder { track_number } => {
                write!(
                    f,
                    "音轨 {:02} 的 INDEX 00 预间隙时间码必须早于 INDEX 01",
                    track_number
                )
            }
            Self::DuplicateTrackNumber { track_number } => {
                write!(f, "CUE 表存在重复音轨编号：{:02}", track_number)
            }
            Self::DuplicateIndexNumber {
                track_number,
                index_number,
            } => {
                write!(
                    f,
                    "音轨 {:02} 存在重复索引编号：{:02}",
                    track_number, index_number
                )
            }
            Self::EmptyCueSheet => write!(f, "CUE 表不包含任何文件或音轨"),
            Self::CueExceedsDiscCapacity {
                total_frames,
                capacity_frames,
            } => {
                write!(
                    f,
                    "CUE 表总帧数 {} 超出光盘容量上限 {} 帧",
                    total_frames, capacity_frames
                )
            }
            Self::TrackTooShort {
                track_number,
                duration_frames,
                min_frames,
            } => {
                write!(
                    f,
                    "音轨 {:02} 时长为 {} 帧，低于红皮书最小时长 {} 帧",
                    track_number, duration_frames, min_frames
                )
            }
            Self::InvalidEventNumber { event_number } => {
                write!(
                    f,
                    "EDL 事件编号非法：{}（CMX3600 范围须为 1 至 999）",
                    event_number
                )
            }
            Self::DuplicateEventNumber { event_number } => {
                write!(f, "EDL 存在重复事件编号：{:03}", event_number)
            }
            Self::EventNumberNotAscending { previous, current } => {
                write!(
                    f,
                    "EDL 事件编号未递增：前一条为 {:03}，当前为 {:03}",
                    previous, current
                )
            }
            Self::InvalidReelName {
                event_number,
                reel_name,
                reason,
            } => {
                write!(
                    f,
                    "事件 {:03} 磁带卷名 \"{}\" 非法：{}",
                    event_number, reel_name, reason
                )
            }
            Self::InvalidEditDuration {
                event_number,
                reason,
            } => {
                write!(f, "事件 {:03} 编辑时长非法：{}", event_number, reason)
            }
            Self::InvalidTransition {
                event_number,
                reason,
            } => {
                write!(f, "事件 {:03} 转场配置非法：{}", event_number, reason)
            }
            Self::InvalidWipeCode { event_number, code } => {
                write!(
                    f,
                    "事件 {:03} 划像转场代码非法：{}（范围须为 1 至 999）",
                    event_number, code
                )
            }
            Self::DurationMismatch {
                event_number,
                source_frames,
                record_frames,
            } => {
                write!(
                    f,
                    "事件 {:03} 源时长（{} 帧）与记录时长（{} 帧）不一致",
                    event_number, source_frames, record_frames
                )
            }
            Self::FcmMismatch {
                event_number,
                expected_drop_frame,
                actual_drop_frame,
            } => {
                let exp = if *expected_drop_frame {
                    "丢帧"
                } else {
                    "非丢帧"
                };
                let act = if *actual_drop_frame {
                    "丢帧"
                } else {
                    "非丢帧"
                };
                write!(
                    f,
                    "事件 {:03} 时间码制式与文件头 FCM 不一致：期望{}，实际{}",
                    event_number, exp, act
                )
            }
            Self::RecordOverlap {
                previous_event,
                current_event,
                track_key,
            } => {
                write!(
                    f,
                    "轨道 {} 上事件 {:03} 与 {:03} 的记录时间区间发生重叠",
                    track_key, previous_event, current_event
                )
            }
            Self::EmptyEdlDocument => write!(f, "EDL 文档不包含任何剪辑事件"),
            Self::ArithmeticOverflow { context } => {
                write!(f, "数值计算溢出：{}", context)
            }
        }
    }
}

impl Error for ExportSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditIssue {
    pub severity: AuditSeverity,
    pub code: String,
    pub location: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub issues: Vec<AuditIssue>,
    pub checksum_fnv1a64: u64,
}

impl AuditReport {
    pub fn new() -> Self {
        Self {
            issues: Vec::new(),
            checksum_fnv1a64: FNV1A_OFFSET_BASIS,
        }
    }

    pub fn push(&mut self, severity: AuditSeverity, code: &str, location: &str, message: String) {
        self.issues.push(AuditIssue {
            severity,
            code: code.to_string(),
            location: location.to_string(),
            message,
        });
    }

    pub fn error_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == AuditSeverity::Error)
            .count()
    }

    pub fn warning_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == AuditSeverity::Warning)
            .count()
    }

    pub fn info_count(&self) -> usize {
        self.issues
            .iter()
            .filter(|i| i.severity == AuditSeverity::Info)
            .count()
    }

    pub fn is_valid(&self) -> bool {
        self.error_count() == 0
    }
}

impl Default for AuditReport {
    fn default() -> Self {
        Self::new()
    }
}

pub fn fnv1a64_bytes(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn validate_single_line_text(
    field: &str,
    value: &str,
    allow_empty: bool,
    forbid_quotes: bool,
) -> Result<(), ExportSpecError> {
    if !allow_empty && value.trim().is_empty() {
        return Err(ExportSpecError::InvalidTextField {
            field: field.to_string(),
            reason: "不能为空白字符串".to_string(),
        });
    }
    if value.contains('\n') || value.contains('\r') {
        return Err(ExportSpecError::InvalidTextField {
            field: field.to_string(),
            reason: "不能包含换行符".to_string(),
        });
    }
    if forbid_quotes && value.contains('"') {
        return Err(ExportSpecError::InvalidTextField {
            field: field.to_string(),
            reason: "不能包含未转义的双引号".to_string(),
        });
    }
    Ok(())
}

pub fn validate_catalog_number(catalog: &str) -> Result<(), ExportSpecError> {
    if catalog.len() != 13 || !catalog.bytes().all(|b| b.is_ascii_digit()) {
        return Err(ExportSpecError::InvalidCatalogNumber {
            catalog: catalog.to_string(),
        });
    }
    Ok(())
}

pub fn validate_isrc_code(isrc: &str) -> Result<(), ExportSpecError> {
    let bytes = isrc.as_bytes();
    if bytes.len() != 12 {
        return Err(ExportSpecError::InvalidIsrcCode {
            isrc: isrc.to_string(),
        });
    }
    let country_ok = bytes[0].is_ascii_alphabetic() && bytes[1].is_ascii_alphabetic();
    let registrant_ok = bytes[2..5].iter().all(|b| b.is_ascii_alphanumeric());
    let year_ok = bytes[5].is_ascii_digit() && bytes[6].is_ascii_digit();
    let designation_ok = bytes[7..12].iter().all(|b| b.is_ascii_digit());
    if !(country_ok && registrant_ok && year_ok && designation_ok) {
        return Err(ExportSpecError::InvalidIsrcCode {
            isrc: isrc.to_string(),
        });
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleRoundingMode {
    Floor,
    Nearest,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CdTimecode {
    minutes: u32,
    seconds: u8,
    frames: u8,
}

impl CdTimecode {
    pub fn new(minutes: u32, seconds: u8, frames: u8) -> Result<Self, ExportSpecError> {
        if seconds >= CD_SECONDS_PER_MINUTE as u8 || frames >= CD_FRAMES_PER_SECOND as u8 {
            return Err(ExportSpecError::InvalidCdTimecode {
                minutes,
                seconds,
                frames,
            });
        }
        Ok(Self {
            minutes,
            seconds,
            frames,
        })
    }

    pub fn zero() -> Self {
        Self {
            minutes: 0,
            seconds: 0,
            frames: 0,
        }
    }

    pub fn minutes(self) -> u32 {
        self.minutes
    }

    pub fn seconds(self) -> u8 {
        self.seconds
    }

    pub fn frames(self) -> u8 {
        self.frames
    }

    pub fn to_total_frames(self) -> Result<u64, ExportSpecError> {
        let min_frames = u64::from(self.minutes)
            .checked_mul(CD_FRAMES_PER_MINUTE)
            .ok_or(ExportSpecError::ArithmeticOverflow {
                context: "CD 时间码分钟转帧",
            })?;
        let sec_frames = u64::from(self.seconds)
            .checked_mul(CD_FRAMES_PER_SECOND)
            .ok_or(ExportSpecError::ArithmeticOverflow {
                context: "CD 时间码秒转帧",
            })?;
        min_frames
            .checked_add(sec_frames)
            .and_then(|v| v.checked_add(u64::from(self.frames)))
            .ok_or(ExportSpecError::ArithmeticOverflow {
                context: "CD 时间码总帧数累加",
            })
    }

    pub fn from_total_frames(total_frames: u64) -> Result<Self, ExportSpecError> {
        let minutes_u64 = total_frames / CD_FRAMES_PER_MINUTE;
        let minutes =
            u32::try_from(minutes_u64).map_err(|_| ExportSpecError::ArithmeticOverflow {
                context: "CD 时间码总帧数转分钟",
            })?;
        let rem = total_frames % CD_FRAMES_PER_MINUTE;
        let seconds = (rem / CD_FRAMES_PER_SECOND) as u8;
        let frames = (rem % CD_FRAMES_PER_SECOND) as u8;
        Self::new(minutes, seconds, frames)
    }

    pub fn from_sample(
        sample: u64,
        sample_rate_hz: u32,
        rounding: SampleRoundingMode,
    ) -> Result<Self, ExportSpecError> {
        if sample_rate_hz == 0 {
            return Err(ExportSpecError::InvalidSampleRate { sample_rate_hz });
        }
        let sr = u128::from(sample_rate_hz);
        let numerator = u128::from(sample) * u128::from(CD_FRAMES_PER_SECOND);
        let total_frames_u128 = match rounding {
            SampleRoundingMode::Floor => numerator / sr,
            SampleRoundingMode::Nearest => (numerator + (sr / 2)) / sr,
            SampleRoundingMode::Ceil => {
                if numerator == 0 {
                    0
                } else {
                    (numerator + sr - 1) / sr
                }
            }
        };
        let total_frames =
            u64::try_from(total_frames_u128).map_err(|_| ExportSpecError::ArithmeticOverflow {
                context: "采样位置转 CD 帧数",
            })?;
        Self::from_total_frames(total_frames)
    }

    pub fn parse(raw: &str) -> Result<Self, ExportSpecError> {
        let parts: Vec<&str> = raw.trim().split(':').collect();
        if parts.len() != 3 {
            return Err(ExportSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            });
        }
        if parts[0].len() < 2
            || parts[1].len() != 2
            || parts[2].len() != 2
            || !parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
        {
            return Err(ExportSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            });
        }
        let minutes =
            parts[0]
                .parse::<u32>()
                .map_err(|_| ExportSpecError::InvalidTimecodeFormat {
                    raw: raw.to_string(),
                })?;
        let seconds =
            parts[1]
                .parse::<u8>()
                .map_err(|_| ExportSpecError::InvalidTimecodeFormat {
                    raw: raw.to_string(),
                })?;
        let frames =
            parts[2]
                .parse::<u8>()
                .map_err(|_| ExportSpecError::InvalidTimecodeFormat {
                    raw: raw.to_string(),
                })?;
        Self::new(minutes, seconds, frames)
    }

    pub fn format_mm_ss_ff(self) -> String {
        format!("{:02}:{:02}:{:02}", self.minutes, self.seconds, self.frames)
    }

    pub fn add_frames(self, delta: u64) -> Result<Self, ExportSpecError> {
        let total = self.to_total_frames()?;
        let next = total
            .checked_add(delta)
            .ok_or(ExportSpecError::ArithmeticOverflow {
                context: "CD 时间码增加帧数",
            })?;
        Self::from_total_frames(next)
    }
}

impl fmt::Display for CdTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:02}:{:02}:{:02}",
            self.minutes, self.seconds, self.frames
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueFileType {
    Wave,
    Mp3,
    Aiff,
    Binary,
    Motorola,
}

impl CueFileType {
    pub fn as_cue_token(self) -> &'static str {
        match self {
            Self::Wave => "WAVE",
            Self::Mp3 => "MP3",
            Self::Aiff => "AIFF",
            Self::Binary => "BINARY",
            Self::Motorola => "MOTOROLA",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueTrackMode {
    Audio,
    Cdg,
    Mode1Bytes2048,
    Mode1Bytes2352,
    Mode2Bytes2336,
    Mode2Bytes2352,
}

impl CueTrackMode {
    pub fn as_cue_token(self) -> &'static str {
        match self {
            Self::Audio => "AUDIO",
            Self::Cdg => "CDG",
            Self::Mode1Bytes2048 => "MODE1/2048",
            Self::Mode1Bytes2352 => "MODE1/2352",
            Self::Mode2Bytes2336 => "MODE2/2336",
            Self::Mode2Bytes2352 => "MODE2/2352",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CueTrackFlag {
    Dcp,
    Ch4,
    Pre,
    Scms,
}

impl CueTrackFlag {
    pub fn as_cue_token(self) -> &'static str {
        match self {
            Self::Dcp => "DCP",
            Self::Ch4 => "4CH",
            Self::Pre => "PRE",
            Self::Scms => "SCMS",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueIndex {
    pub number: u8,
    pub timecode: CdTimecode,
}

impl CueIndex {
    pub fn new(number: u8, timecode: CdTimecode) -> Result<Self, ExportSpecError> {
        if number > 99 {
            return Err(ExportSpecError::InvalidIndexNumber {
                index_number: number,
            });
        }
        Ok(Self { number, timecode })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueTrack {
    pub number: u8,
    pub mode: CueTrackMode,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub isrc: Option<String>,
    pub flags: BTreeSet<CueTrackFlag>,
    pub pregap: Option<CdTimecode>,
    pub postgap: Option<CdTimecode>,
    pub indices: BTreeMap<u8, CdTimecode>,
    pub rem_fields: BTreeMap<String, String>,
}

impl CueTrack {
    pub fn new_audio(number: u8, index01: CdTimecode) -> Result<Self, ExportSpecError> {
        if !(1..=99).contains(&number) {
            return Err(ExportSpecError::InvalidTrackNumber {
                track_number: number,
            });
        }
        let mut indices = BTreeMap::new();
        indices.insert(1, index01);
        Ok(Self {
            number,
            mode: CueTrackMode::Audio,
            title: None,
            performer: None,
            songwriter: None,
            isrc: None,
            flags: BTreeSet::new(),
            pregap: None,
            postgap: None,
            indices,
            rem_fields: BTreeMap::new(),
        })
    }

    pub fn set_index(
        &mut self,
        index_number: u8,
        timecode: CdTimecode,
    ) -> Result<(), ExportSpecError> {
        if index_number > 99 {
            return Err(ExportSpecError::InvalidIndexNumber { index_number });
        }
        self.indices.insert(index_number, timecode);
        Ok(())
    }

    pub fn set_isrc(&mut self, isrc: &str) -> Result<(), ExportSpecError> {
        let normalized = isrc.trim().to_ascii_uppercase();
        validate_isrc_code(&normalized)?;
        self.isrc = Some(normalized);
        Ok(())
    }

    pub fn index00(&self) -> Option<CdTimecode> {
        self.indices.get(&0).copied()
    }

    pub fn index01(&self) -> Option<CdTimecode> {
        self.indices.get(&1).copied()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueFileEntry {
    pub file_name: String,
    pub file_type: CueFileType,
    pub tracks: Vec<CueTrack>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueSheet {
    pub catalog: Option<String>,
    pub title: Option<String>,
    pub performer: Option<String>,
    pub songwriter: Option<String>,
    pub rem_fields: BTreeMap<String, String>,
    pub files: Vec<CueFileEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueAuditPolicy {
    pub strict_red_book: bool,
    pub max_disc_frames: u64,
    pub min_track_frames: u64,
    pub min_initial_pregap_frames: u64,
    pub require_contiguous_tracks: bool,
    pub require_audio_mode: bool,
}

impl Default for CueAuditPolicy {
    fn default() -> Self {
        Self {
            strict_red_book: true,
            max_disc_frames: CD_MAX_STANDARD_FRAMES,
            min_track_frames: CD_MIN_TRACK_FRAMES,
            min_initial_pregap_frames: CD_MIN_INITIAL_PREGAP_FRAMES,
            require_contiguous_tracks: true,
            require_audio_mode: true,
        }
    }
}

impl CueSheet {
    pub fn new(title: Option<String>, performer: Option<String>) -> Self {
        Self {
            catalog: None,
            title,
            performer,
            songwriter: None,
            rem_fields: BTreeMap::new(),
            files: Vec::new(),
        }
    }

    pub fn set_catalog(&mut self, catalog: &str) -> Result<(), ExportSpecError> {
        let trimmed = catalog.trim();
        validate_catalog_number(trimmed)?;
        self.catalog = Some(trimmed.to_string());
        Ok(())
    }

    pub fn add_rem(&mut self, key: &str, value: &str) -> Result<(), ExportSpecError> {
        validate_single_line_text("REM 键名", key, false, true)?;
        validate_single_line_text("REM 值", value, false, false)?;
        self.rem_fields
            .insert(key.trim().to_ascii_uppercase(), value.trim().to_string());
        Ok(())
    }

    pub fn audit(&self, policy: &CueAuditPolicy) -> AuditReport {
        let mut report = AuditReport::new();
        if let Some(catalog) = &self.catalog {
            if let Err(err) = validate_catalog_number(catalog) {
                report.push(
                    AuditSeverity::Error,
                    "CUE_CATALOG_INVALID",
                    "全局头",
                    err.to_string(),
                );
            }
        }
        if let Some(title) = &self.title {
            if let Err(err) = validate_single_line_text("TITLE", title, false, true) {
                report.push(
                    AuditSeverity::Error,
                    "CUE_TITLE_INVALID",
                    "全局头",
                    err.to_string(),
                );
            }
        }
        if let Some(performer) = &self.performer {
            if let Err(err) = validate_single_line_text("PERFORMER", performer, false, true) {
                report.push(
                    AuditSeverity::Error,
                    "CUE_PERFORMER_INVALID",
                    "全局头",
                    err.to_string(),
                );
            }
        }
        if let Some(songwriter) = &self.songwriter {
            if let Err(err) = validate_single_line_text("SONGWRITER", songwriter, false, true) {
                report.push(
                    AuditSeverity::Error,
                    "CUE_SONGWRITER_INVALID",
                    "全局头",
                    err.to_string(),
                );
            }
        }

        if self.files.is_empty() {
            report.push(
                AuditSeverity::Error,
                "CUE_EMPTY",
                "全局",
                "CUE 表不包含任何 FILE 条目".to_string(),
            );
            return report;
        }

        let mut seen_tracks = BTreeSet::new();
        let mut prev_track_number: Option<u8> = None;
        let mut max_frame_seen: u64 = 0;

        for (file_idx, file) in self.files.iter().enumerate() {
            let file_loc = format!("文件#{}", file_idx + 1);
            if let Err(err) = validate_single_line_text("FILE", &file.file_name, false, true) {
                report.push(
                    AuditSeverity::Error,
                    "CUE_FILE_NAME_INVALID",
                    &file_loc,
                    err.to_string(),
                );
            }
            if file.tracks.is_empty() {
                report.push(
                    AuditSeverity::Error,
                    "CUE_FILE_EMPTY",
                    &file_loc,
                    format!("文件 \"{}\" 不包含任何音轨", file.file_name),
                );
                continue;
            }

            let mut prev_file_index_frames: Option<u64> = None;
            let mut prev_track_start_in_file: Option<(u8, u64)> = None;

            for track in &file.tracks {
                let track_loc = format!("音轨 {:02}", track.number);
                if !(1..=99).contains(&track.number) {
                    report.push(
                        AuditSeverity::Error,
                        "CUE_TRACK_NUMBER_RANGE",
                        &track_loc,
                        format!("音轨编号 {} 超出 1 至 99 范围", track.number),
                    );
                }
                if !seen_tracks.insert(track.number) {
                    report.push(
                        AuditSeverity::Error,
                        "CUE_TRACK_DUPLICATE",
                        &track_loc,
                        format!("音轨编号 {:02} 重复", track.number),
                    );
                }
                if let Some(prev_num) = prev_track_number {
                    if track.number <= prev_num {
                        report.push(
                            AuditSeverity::Error,
                            "CUE_TRACK_ORDER",
                            &track_loc,
                            format!(
                                "音轨编号未递增：前轨 {:02}，当前 {:02}",
                                prev_num, track.number
                            ),
                        );
                    } else if policy.require_contiguous_tracks && track.number != prev_num + 1 {
                        report.push(
                            AuditSeverity::Warning,
                            "CUE_TRACK_GAP",
                            &track_loc,
                            format!(
                                "音轨编号不连续：从 {:02} 跳至 {:02}",
                                prev_num, track.number
                            ),
                        );
                    }
                } else if policy.require_contiguous_tracks && track.number != 1 {
                    report.push(
                        AuditSeverity::Warning,
                        "CUE_FIRST_TRACK_NOT_ONE",
                        &track_loc,
                        format!("首轨编号为 {:02}，红皮书建议从 01 开始", track.number),
                    );
                }
                prev_track_number = Some(track.number);

                if policy.require_audio_mode && track.mode != CueTrackMode::Audio {
                    report.push(
                        AuditSeverity::Warning,
                        "CUE_NON_AUDIO_MODE",
                        &track_loc,
                        format!(
                            "音轨模式为 {}，非红皮书 AUDIO 模式",
                            track.mode.as_cue_token()
                        ),
                    );
                }

                if let Some(title) = &track.title {
                    if let Err(err) = validate_single_line_text("TITLE", title, false, true) {
                        report.push(
                            AuditSeverity::Error,
                            "CUE_TRACK_TITLE_INVALID",
                            &track_loc,
                            err.to_string(),
                        );
                    }
                }
                if let Some(performer) = &track.performer {
                    if let Err(err) = validate_single_line_text("PERFORMER", performer, false, true)
                    {
                        report.push(
                            AuditSeverity::Error,
                            "CUE_TRACK_PERFORMER_INVALID",
                            &track_loc,
                            err.to_string(),
                        );
                    }
                }
                if let Some(isrc) = &track.isrc {
                    if let Err(err) = validate_isrc_code(isrc) {
                        report.push(
                            AuditSeverity::Error,
                            "CUE_ISRC_INVALID",
                            &track_loc,
                            err.to_string(),
                        );
                    }
                }

                let idx01 = track.index01();
                if idx01.is_none() {
                    report.push(
                        AuditSeverity::Error,
                        "CUE_INDEX01_MISSING",
                        &track_loc,
                        format!("音轨 {:02} 缺少必需的 INDEX 01", track.number),
                    );
                }

                let mut prev_idx_num_in_track: Option<u8> = None;
                let mut prev_idx_frames_in_track: Option<u64> = None;
                for (&idx_num, &idx_tc) in &track.indices {
                    if idx_num > 99 {
                        report.push(
                            AuditSeverity::Error,
                            "CUE_INDEX_NUMBER_RANGE",
                            &track_loc,
                            format!("索引编号 {} 超出 0 至 99 范围", idx_num),
                        );
                    }
                    match idx_tc.to_total_frames() {
                        Ok(frames) => {
                            if frames > max_frame_seen {
                                max_frame_seen = frames;
                            }
                            if let Some(prev_f) = prev_idx_frames_in_track {
                                if frames < prev_f {
                                    report.push(
                                        AuditSeverity::Error,
                                        "CUE_INDEX_ORDER",
                                        &track_loc,
                                        format!("INDEX {:02} 时间码早于上一索引", idx_num),
                                    );
                                } else if idx_num == 1
                                    && prev_idx_num_in_track == Some(0)
                                    && frames == prev_f
                                {
                                    report.push(
                                        AuditSeverity::Warning,
                                        "CUE_ZERO_LENGTH_PREGAP",
                                        &track_loc,
                                        "INDEX 00 与 INDEX 01 时间码相同，存在零长度预间隙"
                                            .to_string(),
                                    );
                                }
                            }
                            if let Some(file_prev_f) = prev_file_index_frames {
                                if frames < file_prev_f {
                                    report.push(
                                        AuditSeverity::Error,
                                        "CUE_FILE_INDEX_ORDER",
                                        &track_loc,
                                        format!(
                                            "文件 \"{}\" 内 INDEX {:02} 时间码倒退",
                                            file.file_name, idx_num
                                        ),
                                    );
                                }
                            }
                            prev_idx_num_in_track = Some(idx_num);
                            prev_idx_frames_in_track = Some(frames);
                            prev_file_index_frames = Some(frames);
                        }
                        Err(err) => {
                            report.push(
                                AuditSeverity::Error,
                                "CUE_INDEX_OVERFLOW",
                                &track_loc,
                                err.to_string(),
                            );
                        }
                    }
                }

                if policy.strict_red_book && track.number == 1 {
                    if let (Some(i00), Some(i01)) = (track.index00(), idx01) {
                        if let (Ok(f00), Ok(f01)) = (i00.to_total_frames(), i01.to_total_frames()) {
                            let pregap_frames = f01.saturating_sub(f00);
                            if pregap_frames < policy.min_initial_pregap_frames {
                                report.push(
                                    AuditSeverity::Warning,
                                    "CUE_INITIAL_PREGAP_SHORT",
                                    &track_loc,
                                    format!(
                                        "首轨预间隙为 {} 帧，低于红皮书建议的 {} 帧（2 秒）",
                                        pregap_frames, policy.min_initial_pregap_frames
                                    ),
                                );
                            }
                        }
                    }
                }

                if let Some(i01) = idx01 {
                    if let Ok(curr_start) = i01.to_total_frames() {
                        if let Some((prev_num, prev_start)) = prev_track_start_in_file {
                            let seg_end =
                                match track.index00().and_then(|tc| tc.to_total_frames().ok()) {
                                    Some(v) => v,
                                    None => curr_start,
                                };
                            let duration = seg_end.saturating_sub(prev_start);
                            if policy.strict_red_book && duration < policy.min_track_frames {
                                report.push(
                                    AuditSeverity::Warning,
                                    "CUE_TRACK_TOO_SHORT",
                                    &format!("音轨 {:02}", prev_num),
                                    format!(
                                        "音轨 {:02} 有效时长 {} 帧，低于红皮书最小时长 {} 帧（4 秒）",
                                        prev_num, duration, policy.min_track_frames
                                    ),
                                );
                            }
                        }
                        prev_track_start_in_file = Some((track.number, curr_start));
                    }
                }
            }
        }

        if policy.strict_red_book && max_frame_seen > policy.max_disc_frames {
            report.push(
                AuditSeverity::Error,
                "CUE_DISC_CAPACITY_EXCEEDED",
                "全局",
                format!(
                    "最大索引帧位置 {} 超出光盘容量上限 {} 帧",
                    max_frame_seen, policy.max_disc_frames
                ),
            );
        }

        let exported = self.format_unchecked();
        report.checksum_fnv1a64 = fnv1a64_bytes(exported.as_bytes());
        report
    }

    fn format_unchecked(&self) -> String {
        let mut out = String::new();
        for (k, v) in &self.rem_fields {
            out.push_str(&format!("REM {} {}\n", k, v));
        }
        if let Some(catalog) = &self.catalog {
            out.push_str(&format!("CATALOG {}\n", catalog));
        }
        if let Some(performer) = &self.performer {
            out.push_str(&format!("PERFORMER \"{}\"\n", performer));
        }
        if let Some(songwriter) = &self.songwriter {
            out.push_str(&format!("SONGWRITER \"{}\"\n", songwriter));
        }
        if let Some(title) = &self.title {
            out.push_str(&format!("TITLE \"{}\"\n", title));
        }
        for file in &self.files {
            out.push_str(&format!(
                "FILE \"{}\" {}\n",
                file.file_name,
                file.file_type.as_cue_token()
            ));
            for track in &file.tracks {
                out.push_str(&format!(
                    "  TRACK {:02} {}\n",
                    track.number,
                    track.mode.as_cue_token()
                ));
                for (k, v) in &track.rem_fields {
                    out.push_str(&format!("    REM {} {}\n", k, v));
                }
                if let Some(title) = &track.title {
                    out.push_str(&format!("    TITLE \"{}\"\n", title));
                }
                if let Some(performer) = &track.performer {
                    out.push_str(&format!("    PERFORMER \"{}\"\n", performer));
                }
                if let Some(songwriter) = &track.songwriter {
                    out.push_str(&format!("    SONGWRITER \"{}\"\n", songwriter));
                }
                if let Some(isrc) = &track.isrc {
                    out.push_str(&format!("    ISRC {}\n", isrc));
                }
                if !track.flags.is_empty() {
                    let tokens: Vec<&str> =
                        track.flags.iter().map(|flag| flag.as_cue_token()).collect();
                    out.push_str(&format!("    FLAGS {}\n", tokens.join(" ")));
                }
                if let Some(pregap) = track.pregap {
                    out.push_str(&format!("    PREGAP {}\n", pregap));
                }
                for (&idx_num, &idx_tc) in &track.indices {
                    out.push_str(&format!("    INDEX {:02} {}\n", idx_num, idx_tc));
                }
                if let Some(postgap) = track.postgap {
                    out.push_str(&format!("    POSTGAP {}\n", postgap));
                }
            }
        }
        out
    }

    pub fn export_cue_sheet(&self, policy: &CueAuditPolicy) -> Result<String, ExportSpecError> {
        let report = self.audit(policy);
        if let Some(first_err) = report
            .issues
            .iter()
            .find(|issue| issue.severity == AuditSeverity::Error)
        {
            return Err(ExportSpecError::InvalidTextField {
                field: format!("CUE({})", first_err.code),
                reason: first_err.message.clone(),
            });
        }
        Ok(self.format_unchecked())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997NonDrop,
    Fps2997Drop,
    Fps30,
    Fps50,
    Fps5994NonDrop,
    Fps5994Drop,
    Fps60,
}

impl SmpteFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997NonDrop | Self::Fps2997Drop | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994NonDrop | Self::Fps5994Drop | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop | Self::Fps5994Drop)
    }

    pub fn drop_frames_per_minute(self) -> u32 {
        match self {
            Self::Fps2997Drop => 2,
            Self::Fps5994Drop => 4,
            _ => 0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976",
            Self::Fps24 => "24",
            Self::Fps25 => "25",
            Self::Fps2997NonDrop => "29.97 NDF",
            Self::Fps2997Drop => "29.97 DF",
            Self::Fps30 => "30",
            Self::Fps50 => "50",
            Self::Fps5994NonDrop => "59.94 NDF",
            Self::Fps5994Drop => "59.94 DF",
            Self::Fps60 => "60",
        }
    }

    pub fn rate_rational(self) -> (u128, u128) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997NonDrop | Self::Fps2997Drop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994NonDrop | Self::Fps5994Drop => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn frames_per_hour_exact(self) -> u64 {
        let fps = u64::from(self.nominal_fps());
        let drop = u64::from(self.drop_frames_per_minute());
        fps * 3_600 - drop * 54
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmpteTimecode {
    hours: u8,
    minutes: u8,
    seconds: u8,
    frames: u8,
    drop_frame: bool,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: SmpteFrameRate,
    ) -> Result<Self, ExportSpecError> {
        let nominal = rate.nominal_fps() as u8;
        let drop_frame = rate.is_drop_frame();
        if hours > 23 || minutes >= 60 || seconds >= 60 || frames >= nominal {
            return Err(ExportSpecError::InvalidSmpteTimecode {
                hours,
                minutes,
                seconds,
                frames,
                drop_frame,
            });
        }
        if drop_frame
            && seconds == 0
            && (minutes % 10 != 0)
            && frames < rate.drop_frames_per_minute() as u8
        {
            return Err(ExportSpecError::InvalidSmpteTimecode {
                hours,
                minutes,
                seconds,
                frames,
                drop_frame,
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

    pub fn zero(rate: SmpteFrameRate) -> Self {
        Self {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
            drop_frame: rate.is_drop_frame(),
        }
    }

    pub fn hours(self) -> u8 {
        self.hours
    }

    pub fn minutes(self) -> u8 {
        self.minutes
    }

    pub fn seconds(self) -> u8 {
        self.seconds
    }

    pub fn frames(self) -> u8 {
        self.frames
    }

    pub fn is_drop_frame(self) -> bool {
        self.drop_frame
    }

    pub fn to_total_frames(self, rate: SmpteFrameRate) -> Result<u64, ExportSpecError> {
        let fps = u64::from(rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);

        if rate.is_drop_frame() {
            let drop = u64::from(rate.drop_frames_per_minute());
            let total_minutes = h * 60 + m;
            let dropped = drop * (total_minutes - total_minutes / 10);
            let nominal_total = (h * 3_600 + m * 60 + s) * fps + f;
            nominal_total
                .checked_sub(dropped)
                .ok_or(ExportSpecError::ArithmeticOverflow {
                    context: "丢帧 SMPTE 时间码转帧数",
                })
        } else {
            Ok((h * 3_600 + m * 60 + s) * fps + f)
        }
    }

    pub fn from_total_frames(
        total_frames: u64,
        rate: SmpteFrameRate,
    ) -> Result<Self, ExportSpecError> {
        let fps = u64::from(rate.nominal_fps());
        let adjusted = if rate.is_drop_frame() {
            let drop = u64::from(rate.drop_frames_per_minute());
            let frames_per_10_min = fps * 600 - drop * 9;
            let frames_per_min = fps * 60 - drop;
            let d = total_frames / frames_per_10_min;
            let m = total_frames % frames_per_10_min;
            let extra = if m < drop {
                0
            } else {
                drop * ((m - drop) / frames_per_min)
            };
            total_frames
                .checked_add(drop * 9 * d)
                .and_then(|v| v.checked_add(extra))
                .ok_or(ExportSpecError::ArithmeticOverflow {
                    context: "帧数转丢帧 SMPTE 时间码",
                })?
        } else {
            total_frames
        };

        let frames = (adjusted % fps) as u8;
        let total_seconds = adjusted / fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours_u64 = total_minutes / 60;
        if hours_u64 > 23 {
            return Err(ExportSpecError::InvalidSmpteTimecode {
                hours: 23,
                minutes: 59,
                seconds: 59,
                frames: (fps - 1) as u8,
                drop_frame: rate.is_drop_frame(),
            });
        }
        Self::new(hours_u64 as u8, minutes, seconds, frames, rate)
    }

    pub fn from_sample(
        sample: u64,
        sample_rate_hz: u32,
        frame_rate: SmpteFrameRate,
        rounding: SampleRoundingMode,
    ) -> Result<Self, ExportSpecError> {
        if sample_rate_hz == 0 {
            return Err(ExportSpecError::InvalidSampleRate { sample_rate_hz });
        }
        let (rate_num, rate_den) = frame_rate.rate_rational();
        let num = u128::from(sample) * rate_num;
        let den = u128::from(sample_rate_hz) * rate_den;
        let total_frames_u128 = match rounding {
            SampleRoundingMode::Floor => num / den,
            SampleRoundingMode::Nearest => (num + den / 2) / den,
            SampleRoundingMode::Ceil => {
                if num == 0 {
                    0
                } else {
                    (num + den - 1) / den
                }
            }
        };
        let total_frames =
            u64::try_from(total_frames_u128).map_err(|_| ExportSpecError::ArithmeticOverflow {
                context: "采样位置转 SMPTE 帧数",
            })?;
        Self::from_total_frames(total_frames, frame_rate)
    }

    pub fn parse(raw: &str, rate: SmpteFrameRate) -> Result<Self, ExportSpecError> {
        let trimmed = raw.trim();
        if trimmed.len() != 11 {
            return Err(ExportSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            });
        }
        let bytes = trimmed.as_bytes();
        let sep = bytes[8] as char;
        if bytes[2] != b':' || bytes[5] != b':' || (sep != ':' && sep != ';') {
            return Err(ExportSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            });
        }
        let is_df = sep == ';';
        if is_df != rate.is_drop_frame() {
            return Err(ExportSpecError::FcmMismatch {
                event_number: 0,
                expected_drop_frame: rate.is_drop_frame(),
                actual_drop_frame: is_df,
            });
        }
        let hours =
            trimmed[0..2]
                .parse::<u8>()
                .map_err(|_| ExportSpecError::InvalidTimecodeFormat {
                    raw: raw.to_string(),
                })?;
        let minutes =
            trimmed[3..5]
                .parse::<u8>()
                .map_err(|_| ExportSpecError::InvalidTimecodeFormat {
                    raw: raw.to_string(),
                })?;
        let seconds =
            trimmed[6..8]
                .parse::<u8>()
                .map_err(|_| ExportSpecError::InvalidTimecodeFormat {
                    raw: raw.to_string(),
                })?;
        let frames =
            trimmed[9..11]
                .parse::<u8>()
                .map_err(|_| ExportSpecError::InvalidTimecodeFormat {
                    raw: raw.to_string(),
                })?;
        Self::new(hours, minutes, seconds, frames, rate)
    }

    pub fn format_smpte(self) -> String {
        let sep = if self.drop_frame { ";" } else { ":" };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_smpte())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FcmMode {
    NonDropFrame,
    DropFrame,
}

impl FcmMode {
    pub fn as_edl_header(self) -> &'static str {
        match self {
            Self::NonDropFrame => "NON-DROP FRAME",
            Self::DropFrame => "DROP FRAME",
        }
    }

    pub fn from_frame_rate(rate: SmpteFrameRate) -> Self {
        if rate.is_drop_frame() {
            Self::DropFrame
        } else {
            Self::NonDropFrame
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::DropFrame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EdlTrackChannel {
    Video,
    Audio1,
    Audio2,
    Audio3,
    Audio4,
    Audio12,
    Audio34,
    AudioAll,
    VideoAndAudio12,
}

impl EdlTrackChannel {
    pub fn as_cmx_token(self) -> &'static str {
        match self {
            Self::Video => "V",
            Self::Audio1 => "A",
            Self::Audio2 => "A2",
            Self::Audio3 => "A3",
            Self::Audio4 => "A4",
            Self::Audio12 => "AA",
            Self::Audio34 => "A34",
            Self::AudioAll => "A1234",
            Self::VideoAndAudio12 => "AA/V",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdlTransition {
    Cut,
    Dissolve { duration_frames: u32 },
    Wipe { code: u16, duration_frames: u32 },
    Key { duration_frames: u32 },
}

impl EdlTransition {
    pub fn as_cmx_token(self) -> String {
        match self {
            Self::Cut => "C        ".to_string(),
            Self::Dissolve { duration_frames } => format!("D    {:03} ", duration_frames),
            Self::Wipe {
                code,
                duration_frames,
            } => format!("W{:03} {:03} ", code, duration_frames),
            Self::Key { duration_frames } => format!("K    {:03} ", duration_frames),
        }
    }

    pub fn duration_frames(self) -> u32 {
        match self {
            Self::Cut => 0,
            Self::Dissolve { duration_frames }
            | Self::Wipe {
                duration_frames, ..
            }
            | Self::Key { duration_frames } => duration_frames,
        }
    }

    pub fn is_overlap_allowed(self) -> bool {
        !matches!(self, Self::Cut)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlEvent {
    pub event_number: u16,
    pub reel_name: String,
    pub channel: EdlTrackChannel,
    pub transition: EdlTransition,
    pub source_in: SmpteTimecode,
    pub source_out: SmpteTimecode,
    pub record_in: SmpteTimecode,
    pub record_out: SmpteTimecode,
    pub from_clip_name: Option<String>,
    pub source_file: Option<String>,
    pub speed_fps_millis: Option<u32>,
    pub comments: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlDocument {
    pub title: String,
    pub fcm: FcmMode,
    pub frame_rate: SmpteFrameRate,
    pub events: Vec<EdlEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdlAuditPolicy {
    pub require_contiguous_event_numbers: bool,
    pub require_source_record_duration_match: bool,
    pub check_record_overlaps: bool,
    pub max_reel_len: usize,
    pub allow_lowercase_reel: bool,
}

impl Default for EdlAuditPolicy {
    fn default() -> Self {
        Self {
            require_contiguous_event_numbers: true,
            require_source_record_duration_match: true,
            check_record_overlaps: true,
            max_reel_len: CMX3600_MAX_REEL_LEN,
            allow_lowercase_reel: false,
        }
    }
}

impl EdlDocument {
    pub fn new(title: &str, frame_rate: SmpteFrameRate) -> Self {
        Self {
            title: title.to_string(),
            fcm: FcmMode::from_frame_rate(frame_rate),
            frame_rate,
            events: Vec::new(),
        }
    }

    pub fn audit(&self, policy: &EdlAuditPolicy) -> AuditReport {
        let mut report = AuditReport::new();
        if let Err(err) = validate_single_line_text("TITLE", &self.title, false, false) {
            report.push(
                AuditSeverity::Error,
                "EDL_TITLE_INVALID",
                "文件头",
                err.to_string(),
            );
        }

        if self.fcm.is_drop_frame() != self.frame_rate.is_drop_frame() {
            report.push(
                AuditSeverity::Error,
                "EDL_HEADER_FCM_MISMATCH",
                "文件头",
                format!(
                    "文件头 FCM（{}）与文档帧率（{}）丢帧属性不一致",
                    self.fcm.as_edl_header(),
                    self.frame_rate.label()
                ),
            );
        }

        if self.events.is_empty() {
            report.push(
                AuditSeverity::Error,
                "EDL_EMPTY",
                "全局",
                "EDL 文档不包含任何剪辑事件".to_string(),
            );
            return report;
        }

        let mut seen_events = BTreeSet::new();
        let mut prev_event_number: Option<u16> = None;
        let mut last_record_by_track: BTreeMap<String, (u16, u64, u64)> = BTreeMap::new();

        for event in &self.events {
            let loc = format!("事件 {:03}", event.event_number);
            if event.event_number == 0 || event.event_number > CMX3600_MAX_EVENT_NUMBER {
                report.push(
                    AuditSeverity::Error,
                    "EDL_EVENT_NUMBER_RANGE",
                    &loc,
                    format!(
                        "事件编号 {} 超出 CMX3600 合法范围（1 至 999）",
                        event.event_number
                    ),
                );
            }
            if !seen_events.insert(event.event_number) {
                report.push(
                    AuditSeverity::Error,
                    "EDL_EVENT_NUMBER_DUPLICATE",
                    &loc,
                    format!("事件编号 {:03} 重复", event.event_number),
                );
            }
            if let Some(prev) = prev_event_number {
                if event.event_number <= prev {
                    report.push(
                        AuditSeverity::Error,
                        "EDL_EVENT_NUMBER_ORDER",
                        &loc,
                        format!(
                            "事件编号未递增：前一条为 {:03}，当前为 {:03}",
                            prev, event.event_number
                        ),
                    );
                } else if policy.require_contiguous_event_numbers && event.event_number != prev + 1
                {
                    report.push(
                        AuditSeverity::Warning,
                        "EDL_EVENT_NUMBER_GAP",
                        &loc,
                        format!(
                            "事件编号不连续：从 {:03} 跳至 {:03}",
                            prev, event.event_number
                        ),
                    );
                }
            } else if policy.require_contiguous_event_numbers && event.event_number != 1 {
                report.push(
                    AuditSeverity::Warning,
                    "EDL_FIRST_EVENT_NOT_ONE",
                    &loc,
                    format!("首条事件编号为 {:03}，建议从 001 开始", event.event_number),
                );
            }
            prev_event_number = Some(event.event_number);

            if event.reel_name.is_empty() {
                report.push(
                    AuditSeverity::Error,
                    "EDL_REEL_EMPTY",
                    &loc,
                    "磁带卷名不能为空".to_string(),
                );
            } else if event.reel_name.len() > policy.max_reel_len {
                report.push(
                    AuditSeverity::Error,
                    "EDL_REEL_TOO_LONG",
                    &loc,
                    format!(
                        "磁带卷名 \"{}\" 长度为 {}，超过 CMX3600 上限 {} 字符",
                        event.reel_name,
                        event.reel_name.len(),
                        policy.max_reel_len
                    ),
                );
            } else if !event.reel_name.bytes().all(|b| {
                b.is_ascii_digit()
                    || b.is_ascii_uppercase()
                    || b == b'_'
                    || (policy.allow_lowercase_reel && b.is_ascii_lowercase())
            }) {
                report.push(
                    AuditSeverity::Error,
                    "EDL_REEL_CHARS_INVALID",
                    &loc,
                    format!(
                        "磁带卷名 \"{}\" 包含非法字符（仅允许 ASCII 大写字母、数字与下划线）",
                        event.reel_name
                    ),
                );
            }

            let expected_df = self.fcm.is_drop_frame();
            for (label, tc) in [
                ("源入点", event.source_in),
                ("源出点", event.source_out),
                ("记录入点", event.record_in),
                ("记录出点", event.record_out),
            ] {
                if tc.is_drop_frame() != expected_df {
                    report.push(
                        AuditSeverity::Error,
                        "EDL_EVENT_FCM_MISMATCH",
                        &loc,
                        format!("{}时间码 {} 与文件头 FCM 丢帧制式不一致", label, tc),
                    );
                }
            }

            let src_in = event.source_in.to_total_frames(self.frame_rate);
            let src_out = event.source_out.to_total_frames(self.frame_rate);
            let rec_in = event.record_in.to_total_frames(self.frame_rate);
            let rec_out = event.record_out.to_total_frames(self.frame_rate);

            if let (Ok(si), Ok(so), Ok(ri), Ok(ro)) = (src_in, src_out, rec_in, rec_out) {
                if so <= si {
                    report.push(
                        AuditSeverity::Error,
                        "EDL_SOURCE_RANGE_INVALID",
                        &loc,
                        format!(
                            "源时间区间非法：出点 {} 不大于入点 {}",
                            event.source_out, event.source_in
                        ),
                    );
                }
                if ro <= ri {
                    report.push(
                        AuditSeverity::Error,
                        "EDL_RECORD_RANGE_INVALID",
                        &loc,
                        format!(
                            "记录时间区间非法：出点 {} 不大于入点 {}",
                            event.record_out, event.record_in
                        ),
                    );
                }
                if so > si && ro > ri {
                    let src_dur = so - si;
                    let rec_dur = ro - ri;
                    if policy.require_source_record_duration_match
                        && event.speed_fps_millis.is_none()
                        && src_dur != rec_dur
                    {
                        report.push(
                            AuditSeverity::Error,
                            "EDL_DURATION_MISMATCH",
                            &loc,
                            format!("源时长（{} 帧）与记录时长（{} 帧）不一致", src_dur, rec_dur),
                        );
                    }
                }
                let rec_dur_opt = if ro > ri { Some(ro - ri) } else { None };
                match event.transition {
                    EdlTransition::Cut => {}
                    EdlTransition::Dissolve { duration_frames }
                    | EdlTransition::Key { duration_frames } => {
                        if duration_frames == 0 {
                            report.push(
                                AuditSeverity::Error,
                                "EDL_TRANSITION_ZERO",
                                &loc,
                                "转场持续帧数必须大于 0".to_string(),
                            );
                        } else if let Some(rec_dur) = rec_dur_opt {
                            if u64::from(duration_frames) > rec_dur {
                                report.push(
                                    AuditSeverity::Warning,
                                    "EDL_TRANSITION_LONGER_THAN_EVENT",
                                    &loc,
                                    format!(
                                        "转场长度 {} 帧大于当前事件记录时长 {} 帧",
                                        duration_frames, rec_dur
                                    ),
                                );
                            }
                        }
                    }
                    EdlTransition::Wipe {
                        code,
                        duration_frames,
                    } => {
                        if code == 0 || code > 999 {
                            report.push(
                                AuditSeverity::Error,
                                "EDL_WIPE_CODE_INVALID",
                                &loc,
                                format!("划像转场代码 {} 非法（范围须为 1 至 999）", code),
                            );
                        }
                        if duration_frames == 0 {
                            report.push(
                                AuditSeverity::Error,
                                "EDL_TRANSITION_ZERO",
                                &loc,
                                "划像转场持续帧数必须大于 0".to_string(),
                            );
                        } else if let Some(rec_dur) = rec_dur_opt {
                            if u64::from(duration_frames) > rec_dur {
                                report.push(
                                    AuditSeverity::Warning,
                                    "EDL_TRANSITION_LONGER_THAN_EVENT",
                                    &loc,
                                    format!(
                                        "划像转场长度 {} 帧大于当前事件记录时长 {} 帧",
                                        duration_frames, rec_dur
                                    ),
                                );
                            }
                        }
                    }
                }
                if ro > ri && policy.check_record_overlaps {
                    let track_key = event.channel.as_cmx_token().to_string();
                    if let Some((prev_num, _prev_ri, prev_ro)) =
                        last_record_by_track.get(&track_key).copied()
                    {
                        if ri < prev_ro && !event.transition.is_overlap_allowed() {
                            report.push(
                                AuditSeverity::Error,
                                "EDL_RECORD_OVERLAP",
                                &loc,
                                format!(
                                    "轨道 {} 上事件 {:03} 与 {:03} 的记录时间区间发生非法重叠",
                                    track_key, prev_num, event.event_number
                                ),
                            );
                        }
                    }
                    last_record_by_track.insert(track_key, (event.event_number, ri, ro));
                }
            } else {
                report.push(
                    AuditSeverity::Error,
                    "EDL_TIMECODE_CONVERSION_FAILED",
                    &loc,
                    "事件时间码换算总帧数失败".to_string(),
                );
            }

            if let Some(clip_name) = &event.from_clip_name {
                if let Err(err) =
                    validate_single_line_text("FROM CLIP NAME", clip_name, false, false)
                {
                    report.push(
                        AuditSeverity::Error,
                        "EDL_CLIP_NAME_INVALID",
                        &loc,
                        err.to_string(),
                    );
                }
            }
            if let Some(src_file) = &event.source_file {
                if let Err(err) = validate_single_line_text("SOURCE FILE", src_file, false, false) {
                    report.push(
                        AuditSeverity::Error,
                        "EDL_SOURCE_FILE_INVALID",
                        &loc,
                        err.to_string(),
                    );
                }
            }
            for comment in &event.comments {
                if let Err(err) = validate_single_line_text("COMMENT", comment, false, false) {
                    report.push(
                        AuditSeverity::Error,
                        "EDL_COMMENT_INVALID",
                        &loc,
                        err.to_string(),
                    );
                }
            }
        }

        let exported = self.format_unchecked();
        report.checksum_fnv1a64 = fnv1a64_bytes(exported.as_bytes());
        report
    }

    fn format_unchecked(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!("TITLE: {}\n", self.title));
        out.push_str(&format!("FCM: {}\n\n", self.fcm.as_edl_header()));
        for event in &self.events {
            let reel_padded = format!("{:<8}", event.reel_name);
            let chan_padded = format!("{:<5}", event.channel.as_cmx_token());
            let trans = event.transition.as_cmx_token();
            out.push_str(&format!(
                "{:03}  {} {} {} {} {} {} {}\n",
                event.event_number,
                reel_padded,
                chan_padded,
                trans,
                event.source_in,
                event.source_out,
                event.record_in,
                event.record_out
            ));
            if let Some(speed_fps_millis) = event.speed_fps_millis {
                let whole = speed_fps_millis / 1_000;
                let frac = (speed_fps_millis % 1_000) / 100;
                out.push_str(&format!(
                    "M2   {}      {:03}.{}                {}\n",
                    reel_padded, whole, frac, event.source_in
                ));
            }
            if let Some(clip_name) = &event.from_clip_name {
                out.push_str(&format!("* FROM CLIP NAME: {}\n", clip_name));
            }
            if let Some(src_file) = &event.source_file {
                out.push_str(&format!("* SOURCE FILE: {}\n", src_file));
            }
            for comment in &event.comments {
                out.push_str(&format!("* {}\n", comment));
            }
        }
        out
    }

    pub fn export_cmx3600_edl(&self, policy: &EdlAuditPolicy) -> Result<String, ExportSpecError> {
        let report = self.audit(policy);
        if let Some(first_err) = report
            .issues
            .iter()
            .find(|issue| issue.severity == AuditSeverity::Error)
        {
            return Err(ExportSpecError::InvalidTextField {
                field: format!("EDL({})", first_err.code),
                reason: first_err.message.clone(),
            });
        }
        Ok(self.format_unchecked())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerKind {
    CdTrackStart,
    CdPreGap,
    CdSubIndex,
    EdlCutEvent,
    Comment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionMarker {
    pub id: String,
    pub kind: MarkerKind,
    pub name: String,
    pub start_sample: u64,
    pub end_sample: Option<u64>,
    pub pregap_samples: Option<u64>,
    pub performer: Option<String>,
    pub isrc: Option<String>,
    pub reel_name: Option<String>,
    pub channel: Option<EdlTrackChannel>,
    pub transition: Option<EdlTransition>,
    pub comments: Vec<String>,
}

pub fn validate_session_markers(markers: &[SessionMarker]) -> Result<(), ExportSpecError> {
    if markers.is_empty() {
        return Err(ExportSpecError::EmptyMarkerCollection);
    }
    let mut seen_ids = BTreeSet::new();
    for marker in markers {
        validate_single_line_text("标记点 ID", &marker.id, false, true)?;
        validate_single_line_text("标记点名称", &marker.name, false, true)?;
        if !seen_ids.insert(marker.id.clone()) {
            return Err(ExportSpecError::DuplicateMarkerId {
                marker_id: marker.id.clone(),
            });
        }
        if let Some(end) = marker.end_sample {
            if end < marker.start_sample {
                return Err(ExportSpecError::InvalidMarkerTimeOrder {
                    marker_id: marker.id.clone(),
                    start_sample: marker.start_sample,
                    end_sample: end,
                });
            }
        }
        if let Some(isrc) = &marker.isrc {
            validate_isrc_code(&isrc.trim().to_ascii_uppercase())?;
        }
    }
    Ok(())
}

pub fn convert_markers_to_cue_sheet(
    album_title: &str,
    album_performer: &str,
    audio_file_name: &str,
    file_type: CueFileType,
    sample_rate_hz: u32,
    rounding: SampleRoundingMode,
    markers: &[SessionMarker],
) -> Result<CueSheet, ExportSpecError> {
    if sample_rate_hz == 0 {
        return Err(ExportSpecError::InvalidSampleRate { sample_rate_hz });
    }
    validate_session_markers(markers)?;

    let mut ordered: Vec<&SessionMarker> = markers
        .iter()
        .filter(|m| matches!(m.kind, MarkerKind::CdTrackStart))
        .collect();
    ordered.sort_by_key(|m| (m.start_sample, m.id.as_str()));

    if ordered.is_empty() {
        return Err(ExportSpecError::EmptyCueSheet);
    }

    let mut tracks = Vec::with_capacity(ordered.len());
    for (idx, marker) in ordered.iter().enumerate() {
        let track_number = u8::try_from(idx + 1)
            .map_err(|_| ExportSpecError::InvalidTrackNumber { track_number: 100 })?;
        let index01 = CdTimecode::from_sample(marker.start_sample, sample_rate_hz, rounding)?;
        let mut track = CueTrack::new_audio(track_number, index01)?;
        track.title = Some(marker.name.clone());
        track.performer = marker
            .performer
            .clone()
            .or_else(|| Some(album_performer.to_string()));
        if let Some(isrc) = &marker.isrc {
            track.set_isrc(isrc)?;
        }
        if let Some(pregap_samples) = marker.pregap_samples {
            if pregap_samples > 0 {
                let pregap_start_sample = marker.start_sample.saturating_sub(pregap_samples);
                let index00 =
                    CdTimecode::from_sample(pregap_start_sample, sample_rate_hz, rounding)?;
                track.set_index(0, index00)?;
            }
        }
        tracks.push(track);
    }

    let mut sheet = CueSheet::new(
        Some(album_title.to_string()),
        Some(album_performer.to_string()),
    );
    if sample_rate_hz != CD_STANDARD_SAMPLE_RATE {
        sheet.add_rem("SOURCE_RATE_HZ", &sample_rate_hz.to_string())?;
    }
    sheet.files.push(CueFileEntry {
        file_name: audio_file_name.to_string(),
        file_type,
        tracks,
    });
    Ok(sheet)
}

pub fn convert_markers_to_edl(
    title: &str,
    sample_rate_hz: u32,
    frame_rate: SmpteFrameRate,
    session_total_samples: u64,
    rounding: SampleRoundingMode,
    markers: &[SessionMarker],
) -> Result<EdlDocument, ExportSpecError> {
    if sample_rate_hz == 0 {
        return Err(ExportSpecError::InvalidSampleRate { sample_rate_hz });
    }
    validate_session_markers(markers)?;

    let mut ordered: Vec<&SessionMarker> = markers
        .iter()
        .filter(|m| matches!(m.kind, MarkerKind::EdlCutEvent | MarkerKind::CdTrackStart))
        .collect();
    ordered.sort_by_key(|m| (m.start_sample, m.id.as_str()));

    if ordered.is_empty() {
        return Err(ExportSpecError::EmptyEdlDocument);
    }

    let mut doc = EdlDocument::new(title, frame_rate);
    for (idx, marker) in ordered.iter().enumerate() {
        let event_number =
            u16::try_from(idx + 1).map_err(|_| ExportSpecError::InvalidEventNumber {
                event_number: 1_000,
            })?;
        if event_number > CMX3600_MAX_EVENT_NUMBER {
            return Err(ExportSpecError::InvalidEventNumber { event_number });
        }
        let next_start = match ordered.get(idx + 1) {
            Some(m) => m.start_sample,
            None => session_total_samples,
        };
        let end_sample = match marker.end_sample {
            Some(v) => v,
            None => next_start,
        };
        if end_sample <= marker.start_sample {
            return Err(ExportSpecError::InvalidEditDuration {
                event_number,
                reason: format!(
                    "结束采样 {} 不大于起始采样 {}",
                    end_sample, marker.start_sample
                ),
            });
        }
        let start_tc =
            SmpteTimecode::from_sample(marker.start_sample, sample_rate_hz, frame_rate, rounding)?;
        let end_tc = SmpteTimecode::from_sample(end_sample, sample_rate_hz, frame_rate, rounding)?;
        let reel_name = match &marker.reel_name {
            Some(name) => name.clone(),
            None => format!("REEL{:03}", event_number),
        };
        doc.events.push(EdlEvent {
            event_number,
            reel_name,
            channel: match marker.channel {
                Some(ch) => ch,
                None => EdlTrackChannel::Audio12,
            },
            transition: match marker.transition {
                Some(tr) => tr,
                None => EdlTransition::Cut,
            },
            source_in: start_tc,
            source_out: end_tc,
            record_in: start_tc,
            record_out: end_tc,
            from_clip_name: Some(marker.name.clone()),
            source_file: None,
            speed_fps_millis: None,
            comments: marker.comments.clone(),
        });
    }

    Ok(doc)
}

#[cfg(test)]
mod tests;
