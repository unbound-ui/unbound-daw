use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SUBFRAMES_PER_FRAME: u64 = 80;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const HOURS_PER_DAY: u64 = 24;
const DEFAULT_SPEC_VERSION: &str = "timeline_video_smpte_dropframe_hitpoint_lock_spec_v1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SmpteHitpointError {
    InvalidTimecodeFormat(String),
    InvalidTimecodeComponent {
        field: &'static str,
        value: u32,
        max: u32,
    },
    DroppedTimecodeValue {
        hours: u32,
        minutes: u32,
        seconds: u32,
        frames: u32,
    },
    InvalidSeparator {
        expected: char,
        found: char,
    },
    FrameIndexOverflow,
    NegativeTimeValue,
    NonFiniteParameter(&'static str),
    InvalidSampleRate(u32),
    InvalidPpq(u32),
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidTempoRange {
        min_bpm_millies: i64,
        max_bpm_millies: i64,
    },
    InvalidStepBpm,
    InvalidSnapTolerance,
    InvalidSubframe(u8),
    DuplicateHitpointId(u64),
    HitpointNotFound(u64),
    HitpointLocked(u64),
    NoHitpointsProvided,
    TooFewHitpointsForFit,
    InvalidBeatOrder,
    InvalidTimeOrder,
    EmptyTempoSegment,
    InvalidTempoSegment,
    InfeasibleTempoFit {
        required_bpm_millies: i64,
        min_bpm_millies: i64,
        max_bpm_millies: i64,
    },
    MissingTargetBeat(u64),
}

impl fmt::Display for SmpteHitpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimecodeFormat(text) => {
                write!(f, "无效的时间码格式：{text}")
            }
            Self::InvalidTimecodeComponent { field, value, max } => {
                write!(f, "时间码字段 {field} 超出范围：{value}（允许上限 {max}）")
            }
            Self::DroppedTimecodeValue {
                hours,
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "丢帧时间码指向被跳过的帧号：{hours:02}:{minutes:02}:{seconds:02};{frames:02}"
                )
            }
            Self::InvalidSeparator { expected, found } => {
                write!(f, "时间码分隔符错误：期望 '{expected}'，实际 '{found}'")
            }
            Self::FrameIndexOverflow => write!(f, "帧编号或时间换算发生整数溢出"),
            Self::NegativeTimeValue => write!(f, "时间位置不能为负数"),
            Self::NonFiniteParameter(name) => write!(f, "参数 {name} 必须为有限数值"),
            Self::InvalidSampleRate(sr) => write!(f, "采样率必须大于零，当前为 {sr}"),
            Self::InvalidPpq(ppq) => write!(f, "每拍脉冲数必须大于零，当前为 {ppq}"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "无效拍号：{numerator}/{denominator}")
            }
            Self::InvalidTempoRange {
                min_bpm_millies,
                max_bpm_millies,
            } => {
                write!(
                    f,
                    "速度范围无效：最小毫拍分 {min_bpm_millies} 必须大于零且不大于最大毫拍分 {max_bpm_millies}"
                )
            }
            Self::InvalidStepBpm => write!(f, "速度搜索步长必须为大于零的有限数值"),
            Self::InvalidSnapTolerance => write!(f, "对齐容差必须为非负有限数值"),
            Self::InvalidSubframe(sf) => write!(f, "子帧编号超出范围：{sf}（允许 0..=79）"),
            Self::DuplicateHitpointId(id) => write!(f, "击点编号重复：{id}"),
            Self::HitpointNotFound(id) => write!(f, "未找到指定击点编号：{id}"),
            Self::HitpointLocked(id) => write!(f, "击点 {id} 已锁定，禁止修改位置或删除"),
            Self::NoHitpointsProvided => write!(f, "击点列表为空，无法执行求解"),
            Self::TooFewHitpointsForFit => write!(f, "至少需要两个有效击点才能求解速度"),
            Self::InvalidBeatOrder => write!(f, "击点目标拍号顺序必须严格递增"),
            Self::InvalidTimeOrder => write!(f, "击点时间顺序必须严格递增"),
            Self::EmptyTempoSegment => write!(f, "速度分段列表不能为空"),
            Self::InvalidTempoSegment => write!(f, "速度分段区间或速度值无效"),
            Self::InfeasibleTempoFit {
                required_bpm_millies,
                min_bpm_millies,
                max_bpm_millies,
            } => {
                write!(
                    f,
                    "所需速度毫拍分 {required_bpm_millies} 超出允许范围 [{min_bpm_millies}, {max_bpm_millies}]"
                )
            }
            Self::MissingTargetBeat(id) => write!(f, "击点 {id} 缺少目标拍号"),
        }
    }
}

impl std::error::Error for SmpteHitpointError {}

fn to_millies(val: f64) -> i64 {
    if !val.is_finite() {
        return 0;
    }
    (val * 1000.0).round() as i64
}

pub fn spec_version() -> &'static str {
    DEFAULT_SPEC_VERSION
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmpteFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Ndf,
    Fps2997Df,
    Fps30,
    Fps50,
    Fps5994Ndf,
    Fps5994Df,
    Fps60,
}

impl SmpteFrameRate {
    pub fn nominal_fps(self) -> u32 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Ndf | Self::Fps2997Df | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994Ndf | Self::Fps5994Df | Self::Fps60 => 60,
        }
    }

    pub fn rational_fps(self) -> (u64, u64) {
        match self {
            Self::Fps23976 => (24000, 1001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Ndf | Self::Fps2997Df => (30000, 1001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994Ndf | Self::Fps5994Df => (60000, 1001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn exact_fps(self) -> f64 {
        let (num, den) = self.rational_fps();
        (num as f64) / (den as f64)
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df | Self::Fps5994Df)
    }

    pub fn drop_frames_per_minute(self) -> u32 {
        match self {
            Self::Fps2997Df => 2,
            Self::Fps5994Df => 4,
            _ => 0,
        }
    }

    pub fn separator(self) -> char {
        if self.is_drop_frame() { ';' } else { ':' }
    }

    pub fn non_drop_equivalent(self) -> Self {
        match self {
            Self::Fps2997Df => Self::Fps2997Ndf,
            Self::Fps5994Df => Self::Fps5994Ndf,
            other => other,
        }
    }

    pub fn frames_per_hour(self) -> u64 {
        let nom = u64::from(self.nominal_fps());
        let drop = u64::from(self.drop_frames_per_minute());
        if drop == 0 {
            nom * SECONDS_PER_MINUTE * MINUTES_PER_HOUR
        } else {
            let frames_per_10min = nom * SECONDS_PER_MINUTE * 10 - drop * 9;
            frames_per_10min * 6
        }
    }

    pub fn frames_per_day(self) -> u64 {
        self.frames_per_hour() * HOURS_PER_DAY
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 帧/秒（非丢帧）",
            Self::Fps24 => "24 帧/秒（非丢帧）",
            Self::Fps25 => "25 帧/秒（非丢帧）",
            Self::Fps2997Ndf => "29.97 帧/秒（非丢帧）",
            Self::Fps2997Df => "29.97 帧/秒（丢帧）",
            Self::Fps30 => "30 帧/秒（非丢帧）",
            Self::Fps50 => "50 帧/秒（非丢帧）",
            Self::Fps5994Ndf => "59.94 帧/秒（非丢帧）",
            Self::Fps5994Df => "59.94 帧/秒（丢帧）",
            Self::Fps60 => "60 帧/秒（非丢帧）",
        }
    }

    pub fn all() -> [Self; 10] {
        [
            Self::Fps23976,
            Self::Fps24,
            Self::Fps25,
            Self::Fps2997Ndf,
            Self::Fps2997Df,
            Self::Fps30,
            Self::Fps50,
            Self::Fps5994Ndf,
            Self::Fps5994Df,
            Self::Fps60,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u32,
    pub minutes: u32,
    pub seconds: u32,
    pub frames: u32,
    pub rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        rate: SmpteFrameRate,
        hours: u32,
        minutes: u32,
        seconds: u32,
        frames: u32,
    ) -> Result<Self, SmpteHitpointError> {
        if minutes >= 60 {
            return Err(SmpteHitpointError::InvalidTimecodeComponent {
                field: "分",
                value: minutes,
                max: 59,
            });
        }
        if seconds >= 60 {
            return Err(SmpteHitpointError::InvalidTimecodeComponent {
                field: "秒",
                value: seconds,
                max: 59,
            });
        }
        let max_frame = rate.nominal_fps().saturating_sub(1);
        if frames > max_frame {
            return Err(SmpteHitpointError::InvalidTimecodeComponent {
                field: "帧",
                value: frames,
                max: max_frame,
            });
        }
        let drop = rate.drop_frames_per_minute();
        if drop > 0 && seconds == 0 && minutes % 10 != 0 && frames < drop {
            return Err(SmpteHitpointError::DroppedTimecodeValue {
                hours,
                minutes,
                seconds,
                frames,
            });
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        })
    }

    pub fn to_frame_index(&self) -> Result<u64, SmpteHitpointError> {
        let nom = u64::from(self.rate.nominal_fps());
        let drop = u64::from(self.rate.drop_frames_per_minute());
        let hours = u64::from(self.hours);
        let minutes = u64::from(self.minutes);
        let seconds = u64::from(self.seconds);
        let frames = u64::from(self.frames);

        let total_seconds = hours
            .checked_mul(3600)
            .and_then(|v| v.checked_add(minutes.saturating_mul(60)))
            .and_then(|v| v.checked_add(seconds))
            .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
        let raw_frames = total_seconds
            .checked_mul(nom)
            .and_then(|v| v.checked_add(frames))
            .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
        if drop == 0 {
            return Ok(raw_frames);
        }
        let total_minutes = hours
            .checked_mul(60)
            .and_then(|v| v.checked_add(minutes))
            .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
        let dropped_total = drop
            .checked_mul(total_minutes - total_minutes / 10)
            .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
        raw_frames
            .checked_sub(dropped_total)
            .ok_or(SmpteHitpointError::FrameIndexOverflow)
    }

    pub fn from_frame_index(
        rate: SmpteFrameRate,
        frame_index: u64,
    ) -> Result<Self, SmpteHitpointError> {
        let nom = u64::from(rate.nominal_fps());
        let drop = u64::from(rate.drop_frames_per_minute());

        let adjusted = if drop == 0 {
            frame_index
        } else {
            let frames_per_min = nom * SECONDS_PER_MINUTE - drop;
            let frames_per_10min = nom * SECONDS_PER_MINUTE * 10 - drop * 9;
            let d = frame_index / frames_per_10min;
            let m = frame_index % frames_per_10min;
            let extra = if m < drop {
                0
            } else {
                drop.checked_mul((m - drop) / frames_per_min)
                    .ok_or(SmpteHitpointError::FrameIndexOverflow)?
            };
            let base_drop = drop
                .checked_mul(9)
                .and_then(|v| v.checked_mul(d))
                .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
            frame_index
                .checked_add(base_drop)
                .and_then(|v| v.checked_add(extra))
                .ok_or(SmpteHitpointError::FrameIndexOverflow)?
        };

        let frames = (adjusted % nom) as u32;
        let total_secs = adjusted / nom;
        let seconds = (total_secs % SECONDS_PER_MINUTE) as u32;
        let total_mins = total_secs / SECONDS_PER_MINUTE;
        let minutes = (total_mins % MINUTES_PER_HOUR) as u32;
        let hours_u64 = total_mins / MINUTES_PER_HOUR;
        let hours = u32::try_from(hours_u64).map_err(|_| SmpteHitpointError::FrameIndexOverflow)?;

        Self::new(rate, hours, minutes, seconds, frames)
    }

    pub fn to_seconds(&self) -> Result<f64, SmpteHitpointError> {
        let frame = self.to_frame_index()?;
        let (num, den) = self.rate.rational_fps();
        Ok((frame as f64) * (den as f64) / (num as f64))
    }

    pub fn from_seconds(rate: SmpteFrameRate, seconds: f64) -> Result<Self, SmpteHitpointError> {
        if !seconds.is_finite() {
            return Err(SmpteHitpointError::NonFiniteParameter("秒数"));
        }
        if seconds < 0.0 {
            return Err(SmpteHitpointError::NegativeTimeValue);
        }
        let (num, den) = rate.rational_fps();
        let frame_f64 = (seconds * (num as f64) / (den as f64)).round();
        if !frame_f64.is_finite() || frame_f64 < 0.0 || frame_f64 > (u64::MAX as f64) {
            return Err(SmpteHitpointError::FrameIndexOverflow);
        }
        Self::from_frame_index(rate, frame_f64 as u64)
    }

    pub fn to_samples(&self, sample_rate: u32) -> Result<u64, SmpteHitpointError> {
        if sample_rate == 0 {
            return Err(SmpteHitpointError::InvalidSampleRate(sample_rate));
        }
        let frame = u128::from(self.to_frame_index()?);
        let (num, den) = self.rate.rational_fps();
        let num_128 = u128::from(num);
        let den_128 = u128::from(den);
        let sr_128 = u128::from(sample_rate);
        let numerator = frame
            .checked_mul(den_128)
            .and_then(|v| v.checked_mul(sr_128))
            .and_then(|v| v.checked_add(num_128 / 2))
            .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
        let samples = numerator / num_128;
        u64::try_from(samples).map_err(|_| SmpteHitpointError::FrameIndexOverflow)
    }

    pub fn from_samples(
        rate: SmpteFrameRate,
        sample_index: u64,
        sample_rate: u32,
    ) -> Result<Self, SmpteHitpointError> {
        if sample_rate == 0 {
            return Err(SmpteHitpointError::InvalidSampleRate(sample_rate));
        }
        let (num, den) = rate.rational_fps();
        let denom = u128::from(den)
            .checked_mul(u128::from(sample_rate))
            .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
        let numer = u128::from(sample_index)
            .checked_mul(u128::from(num))
            .and_then(|v| v.checked_add(denom / 2))
            .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
        let frame_u128 = numer / denom;
        let frame =
            u64::try_from(frame_u128).map_err(|_| SmpteHitpointError::FrameIndexOverflow)?;
        Self::from_frame_index(rate, frame)
    }

    pub fn offset_frames(&self, delta_frames: i64) -> Result<Self, SmpteHitpointError> {
        let base = self.to_frame_index()?;
        let next = if delta_frames >= 0 {
            base.checked_add(delta_frames as u64)
                .ok_or(SmpteHitpointError::FrameIndexOverflow)?
        } else {
            base.checked_sub(delta_frames.unsigned_abs())
                .ok_or(SmpteHitpointError::NegativeTimeValue)?
        };
        Self::from_frame_index(self.rate, next)
    }

    pub fn format_canonical(&self) -> String {
        let sep = self.rate.separator();
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }

    pub fn parse(rate: SmpteFrameRate, text: &str) -> Result<Self, SmpteHitpointError> {
        let trimmed = text.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() != 11 {
            return Err(SmpteHitpointError::InvalidTimecodeFormat(
                trimmed.to_string(),
            ));
        }
        if bytes[2] != b':' || bytes[5] != b':' {
            return Err(SmpteHitpointError::InvalidTimecodeFormat(
                trimmed.to_string(),
            ));
        }
        let found_sep = bytes[8] as char;
        let expected_sep = rate.separator();
        if found_sep != ':' && found_sep != ';' {
            return Err(SmpteHitpointError::InvalidTimecodeFormat(
                trimmed.to_string(),
            ));
        }
        if found_sep != expected_sep {
            return Err(SmpteHitpointError::InvalidSeparator {
                expected: expected_sep,
                found: found_sep,
            });
        }
        let parse_two = |s: &str| -> Result<u32, SmpteHitpointError> {
            if !s.bytes().all(|b| b.is_ascii_digit()) {
                return Err(SmpteHitpointError::InvalidTimecodeFormat(
                    trimmed.to_string(),
                ));
            }
            s.parse::<u32>()
                .map_err(|_| SmpteHitpointError::InvalidTimecodeFormat(trimmed.to_string()))
        };
        let hours = parse_two(&trimmed[0..2])?;
        let minutes = parse_two(&trimmed[3..5])?;
        let seconds = parse_two(&trimmed[6..8])?;
        let frames = parse_two(&trimmed[9..11])?;
        Self::new(rate, hours, minutes, seconds, frames)
    }
}

pub fn subframe_offset_samples(
    rate: SmpteFrameRate,
    subframe_80ths: u8,
    sample_rate: u32,
) -> Result<u64, SmpteHitpointError> {
    if sample_rate == 0 {
        return Err(SmpteHitpointError::InvalidSampleRate(sample_rate));
    }
    if u64::from(subframe_80ths) >= SUBFRAMES_PER_FRAME {
        return Err(SmpteHitpointError::InvalidSubframe(subframe_80ths));
    }
    let (num, den) = rate.rational_fps();
    let denom = u128::from(num)
        .checked_mul(u128::from(SUBFRAMES_PER_FRAME))
        .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
    let numer = u128::from(subframe_80ths)
        .checked_mul(u128::from(den))
        .and_then(|v| v.checked_mul(u128::from(sample_rate)))
        .and_then(|v| v.checked_add(denom / 2))
        .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
    u64::try_from(numer / denom).map_err(|_| SmpteHitpointError::FrameIndexOverflow)
}

#[derive(Debug, Clone, PartialEq)]
pub struct DropFrameDriftReport {
    pub frame_index: u64,
    pub wall_clock_seconds: f64,
    pub df_timecode: SmpteTimecode,
    pub ndf_timecode: SmpteTimecode,
    pub drift_frames: i64,
    pub drift_milliseconds: f64,
}

pub fn compute_df_ndf_drift(
    rate: SmpteFrameRate,
    frame_index: u64,
) -> Result<DropFrameDriftReport, SmpteHitpointError> {
    let df_tc = SmpteTimecode::from_frame_index(rate, frame_index)?;
    let ndf_rate = rate.non_drop_equivalent();
    let ndf_tc = SmpteTimecode::from_frame_index(ndf_rate, frame_index)?;
    let df_as_ndf_frame = SmpteTimecode::new(
        ndf_rate,
        df_tc.hours,
        df_tc.minutes,
        df_tc.seconds,
        df_tc.frames,
    )?
    .to_frame_index()?;
    let drift_frames = (df_as_ndf_frame as i64) - (frame_index as i64);
    let wall_clock_seconds = df_tc.to_seconds()?;
    let drift_milliseconds = (drift_frames as f64) * 1000.0 / rate.exact_fps();
    Ok(DropFrameDriftReport {
        frame_index,
        wall_clock_seconds,
        df_timecode: df_tc,
        ndf_timecode: ndf_tc,
        drift_frames,
        drift_milliseconds,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HitpointLockMode {
    Free,
    LockedToTimecode,
    LockedToBeat,
}

impl HitpointLockMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Free => "自由",
            Self::LockedToTimecode => "锁定时间码",
            Self::LockedToBeat => "锁定拍号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HitpointCategory {
    CueStart,
    Cut,
    Impact,
    Dialogue,
    MusicAccent,
    CueEnd,
}

impl HitpointCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CueStart => "段落起点",
            Self::Cut => "画面切点",
            Self::Impact => "动作击点",
            Self::Dialogue => "对白锚点",
            Self::MusicAccent => "音乐重音",
            Self::CueEnd => "段落终点",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VideoHitpoint {
    pub id: u64,
    pub label: String,
    pub category: HitpointCategory,
    pub lock_mode: HitpointLockMode,
    pub timecode: SmpteTimecode,
    pub frame_index: u64,
    pub seconds: f64,
    pub sample_index: u64,
    pub target_beat: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitpointRegistry {
    rate: SmpteFrameRate,
    sample_rate: u32,
    start_offset_frames: u64,
    entries: BTreeMap<u64, VideoHitpoint>,
}

impl HitpointRegistry {
    pub fn new(
        rate: SmpteFrameRate,
        sample_rate: u32,
        start_offset_frames: u64,
    ) -> Result<Self, SmpteHitpointError> {
        if sample_rate == 0 {
            return Err(SmpteHitpointError::InvalidSampleRate(sample_rate));
        }
        Ok(Self {
            rate,
            sample_rate,
            start_offset_frames,
            entries: BTreeMap::new(),
        })
    }

    pub fn rate(&self) -> SmpteFrameRate {
        self.rate
    }

    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    pub fn start_offset_frames(&self) -> u64 {
        self.start_offset_frames
    }

    pub fn count(&self) -> usize {
        self.entries.len()
    }

    pub fn locked_count(&self) -> usize {
        self.entries
            .values()
            .filter(|hp| hp.lock_mode != HitpointLockMode::Free)
            .count()
    }

    pub fn locked_ids(&self) -> BTreeSet<u64> {
        self.entries
            .values()
            .filter(|hp| hp.lock_mode != HitpointLockMode::Free)
            .map(|hp| hp.id)
            .collect()
    }

    pub fn get(&self, id: u64) -> Option<&VideoHitpoint> {
        self.entries.get(&id)
    }

    pub fn register(
        &mut self,
        id: u64,
        label: String,
        category: HitpointCategory,
        lock_mode: HitpointLockMode,
        frame_index: u64,
        target_beat: Option<f64>,
    ) -> Result<VideoHitpoint, SmpteHitpointError> {
        if self.entries.contains_key(&id) {
            return Err(SmpteHitpointError::DuplicateHitpointId(id));
        }
        if let Some(beat) = target_beat
            && (!beat.is_finite() || beat < 0.0)
        {
            return Err(SmpteHitpointError::NonFiniteParameter("目标拍号"));
        }
        let abs_frame = self
            .start_offset_frames
            .checked_add(frame_index)
            .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
        let timecode = SmpteTimecode::from_frame_index(self.rate, abs_frame)?;
        let local_tc = SmpteTimecode::from_frame_index(self.rate, frame_index)?;
        let seconds = local_tc.to_seconds()?;
        let sample_index = local_tc.to_samples(self.sample_rate)?;
        let hp = VideoHitpoint {
            id,
            label,
            category,
            lock_mode,
            timecode,
            frame_index,
            seconds,
            sample_index,
            target_beat,
        };
        self.entries.insert(id, hp.clone());
        Ok(hp)
    }

    pub fn set_lock_mode(
        &mut self,
        id: u64,
        mode: HitpointLockMode,
    ) -> Result<(), SmpteHitpointError> {
        let hp = self
            .entries
            .get_mut(&id)
            .ok_or(SmpteHitpointError::HitpointNotFound(id))?;
        hp.lock_mode = mode;
        Ok(())
    }

    pub fn reposition_by_frame(
        &mut self,
        id: u64,
        new_frame_index: u64,
    ) -> Result<(), SmpteHitpointError> {
        let hp = self
            .entries
            .get_mut(&id)
            .ok_or(SmpteHitpointError::HitpointNotFound(id))?;
        if hp.lock_mode == HitpointLockMode::LockedToTimecode {
            return Err(SmpteHitpointError::HitpointLocked(id));
        }
        let abs_frame = self
            .start_offset_frames
            .checked_add(new_frame_index)
            .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
        let timecode = SmpteTimecode::from_frame_index(self.rate, abs_frame)?;
        let local_tc = SmpteTimecode::from_frame_index(self.rate, new_frame_index)?;
        hp.frame_index = new_frame_index;
        hp.timecode = timecode;
        hp.seconds = local_tc.to_seconds()?;
        hp.sample_index = local_tc.to_samples(self.sample_rate)?;
        Ok(())
    }

    pub fn assign_target_beat(
        &mut self,
        id: u64,
        target_beat: Option<f64>,
    ) -> Result<(), SmpteHitpointError> {
        let hp = self
            .entries
            .get_mut(&id)
            .ok_or(SmpteHitpointError::HitpointNotFound(id))?;
        if hp.lock_mode == HitpointLockMode::LockedToBeat {
            return Err(SmpteHitpointError::HitpointLocked(id));
        }
        if let Some(beat) = target_beat
            && (!beat.is_finite() || beat < 0.0)
        {
            return Err(SmpteHitpointError::NonFiniteParameter("目标拍号"));
        }
        hp.target_beat = target_beat;
        Ok(())
    }

    pub fn remove(&mut self, id: u64) -> Result<VideoHitpoint, SmpteHitpointError> {
        if let Some(hp) = self.entries.get(&id)
            && hp.lock_mode != HitpointLockMode::Free
        {
            return Err(SmpteHitpointError::HitpointLocked(id));
        }
        self.entries
            .remove(&id)
            .ok_or(SmpteHitpointError::HitpointNotFound(id))
    }

    pub fn ordered_by_time(&self) -> Vec<VideoHitpoint> {
        let mut list: Vec<VideoHitpoint> = self.entries.values().cloned().collect();
        list.sort_by_key(|hp| (hp.frame_index, hp.id));
        list
    }

    pub fn apply_tempo_map_to_beat_locked(
        &mut self,
        tempo_map: &TempoMap,
    ) -> Result<usize, SmpteHitpointError> {
        let mut updated = 0usize;
        for hp in self.entries.values_mut() {
            if hp.lock_mode != HitpointLockMode::LockedToBeat {
                continue;
            }
            let beat = match hp.target_beat {
                Some(b) => b,
                None => continue,
            };
            let new_seconds = tempo_map.beat_to_seconds(beat)?;
            let local_tc = SmpteTimecode::from_seconds(self.rate, new_seconds)?;
            let new_frame = local_tc.to_frame_index()?;
            let abs_frame = self
                .start_offset_frames
                .checked_add(new_frame)
                .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
            hp.frame_index = new_frame;
            hp.timecode = SmpteTimecode::from_frame_index(self.rate, abs_frame)?;
            hp.seconds = new_seconds;
            hp.sample_index = ((new_seconds * (self.sample_rate as f64)).round()).max(0.0) as u64;
            updated += 1;
        }
        Ok(updated)
    }

    pub fn snap_to_nearest_frame(&self, seconds: f64) -> Result<u64, SmpteHitpointError> {
        let tc = SmpteTimecode::from_seconds(self.rate, seconds)?;
        tc.to_frame_index()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoRangePolicy {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub default_bpm: f64,
}

impl TempoRangePolicy {
    pub fn validate(&self) -> Result<(), SmpteHitpointError> {
        if !self.min_bpm.is_finite() || !self.max_bpm.is_finite() || !self.default_bpm.is_finite() {
            return Err(SmpteHitpointError::NonFiniteParameter("速度策略"));
        }
        if self.min_bpm <= 0.0 || self.min_bpm > self.max_bpm {
            return Err(SmpteHitpointError::InvalidTempoRange {
                min_bpm_millies: to_millies(self.min_bpm),
                max_bpm_millies: to_millies(self.max_bpm),
            });
        }
        if self.default_bpm < self.min_bpm || self.default_bpm > self.max_bpm {
            return Err(SmpteHitpointError::InfeasibleTempoFit {
                required_bpm_millies: to_millies(self.default_bpm),
                min_bpm_millies: to_millies(self.min_bpm),
                max_bpm_millies: to_millies(self.max_bpm),
            });
        }
        Ok(())
    }

    pub fn standard_film() -> Self {
        Self {
            min_bpm: 40.0,
            max_bpm: 240.0,
            default_bpm: 120.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSegment {
    pub start_beat: f64,
    pub end_beat: Option<f64>,
    pub bpm: f64,
    pub start_seconds: f64,
    pub end_seconds: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoMap {
    segments: Vec<TempoSegment>,
    beats_per_bar: u16,
    beat_unit: u16,
    ppq: u32,
}

impl TempoMap {
    pub fn new_constant(
        bpm: f64,
        beats_per_bar: u16,
        beat_unit: u16,
        ppq: u32,
    ) -> Result<Self, SmpteHitpointError> {
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(SmpteHitpointError::InvalidTempoSegment);
        }
        validate_meter_and_ppq(beats_per_bar, beat_unit, ppq)?;
        Ok(Self {
            segments: vec![TempoSegment {
                start_beat: 0.0,
                end_beat: None,
                bpm,
                start_seconds: 0.0,
                end_seconds: None,
            }],
            beats_per_bar,
            beat_unit,
            ppq,
        })
    }

    pub fn from_segments(
        segments: Vec<TempoSegment>,
        beats_per_bar: u16,
        beat_unit: u16,
        ppq: u32,
    ) -> Result<Self, SmpteHitpointError> {
        if segments.is_empty() {
            return Err(SmpteHitpointError::EmptyTempoSegment);
        }
        validate_meter_and_ppq(beats_per_bar, beat_unit, ppq)?;
        for (idx, seg) in segments.iter().enumerate() {
            if !seg.start_beat.is_finite()
                || !seg.bpm.is_finite()
                || !seg.start_seconds.is_finite()
                || seg.bpm <= 0.0
                || seg.start_beat < 0.0
                || seg.start_seconds < 0.0
            {
                return Err(SmpteHitpointError::InvalidTempoSegment);
            }
            if let Some(end_b) = seg.end_beat
                && (!end_b.is_finite() || end_b <= seg.start_beat)
            {
                return Err(SmpteHitpointError::InvalidTempoSegment);
            }
            if let Some(end_s) = seg.end_seconds
                && (!end_s.is_finite() || end_s <= seg.start_seconds)
            {
                return Err(SmpteHitpointError::InvalidTempoSegment);
            }
            if idx > 0 {
                let prev = &segments[idx - 1];
                if seg.start_beat <= prev.start_beat || seg.start_seconds <= prev.start_seconds {
                    return Err(SmpteHitpointError::InvalidTempoSegment);
                }
            }
        }
        Ok(Self {
            segments,
            beats_per_bar,
            beat_unit,
            ppq,
        })
    }

    pub fn segments(&self) -> &[TempoSegment] {
        &self.segments
    }

    pub fn beats_per_bar(&self) -> u16 {
        self.beats_per_bar
    }

    pub fn beat_unit(&self) -> u16 {
        self.beat_unit
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn beat_to_seconds(&self, beat: f64) -> Result<f64, SmpteHitpointError> {
        if !beat.is_finite() {
            return Err(SmpteHitpointError::NonFiniteParameter("拍号"));
        }
        if beat < 0.0 {
            return Err(SmpteHitpointError::NegativeTimeValue);
        }
        let mut chosen = &self.segments[0];
        for seg in &self.segments {
            if beat >= seg.start_beat {
                chosen = seg;
            } else {
                break;
            }
        }
        let delta_beats = beat - chosen.start_beat;
        let seconds = chosen.start_seconds + delta_beats * 60.0 / chosen.bpm;
        Ok(seconds)
    }

    pub fn seconds_to_beat(&self, seconds: f64) -> Result<f64, SmpteHitpointError> {
        if !seconds.is_finite() {
            return Err(SmpteHitpointError::NonFiniteParameter("秒数"));
        }
        if seconds < 0.0 {
            return Err(SmpteHitpointError::NegativeTimeValue);
        }
        let mut chosen = &self.segments[0];
        for seg in &self.segments {
            if seconds >= seg.start_seconds {
                chosen = seg;
            } else {
                break;
            }
        }
        let delta_seconds = seconds - chosen.start_seconds;
        let beat = chosen.start_beat + delta_seconds * chosen.bpm / 60.0;
        Ok(beat)
    }

    pub fn beat_to_tick(&self, beat: f64) -> Result<u64, SmpteHitpointError> {
        if !beat.is_finite() {
            return Err(SmpteHitpointError::NonFiniteParameter("拍号"));
        }
        if beat < 0.0 {
            return Err(SmpteHitpointError::NegativeTimeValue);
        }
        let ticks = (beat * (self.ppq as f64)).round();
        if !ticks.is_finite() || ticks < 0.0 || ticks > (u64::MAX as f64) {
            return Err(SmpteHitpointError::FrameIndexOverflow);
        }
        Ok(ticks as u64)
    }

    pub fn tick_to_beat(&self, tick: u64) -> f64 {
        (tick as f64) / (self.ppq as f64)
    }

    pub fn beat_to_bar_beat_tick(&self, beat: f64) -> Result<(u32, u32, u32), SmpteHitpointError> {
        let total_ticks = self.beat_to_tick(beat)?;
        let ticks_per_beat = u64::from(self.ppq);
        let ticks_per_bar = ticks_per_beat
            .checked_mul(u64::from(self.beats_per_bar))
            .ok_or(SmpteHitpointError::FrameIndexOverflow)?;
        let bar = (total_ticks / ticks_per_bar) + 1;
        let rem_bar = total_ticks % ticks_per_bar;
        let beat_in_bar = (rem_bar / ticks_per_beat) + 1;
        let tick_in_beat = rem_bar % ticks_per_beat;
        Ok((bar as u32, beat_in_bar as u32, tick_in_beat as u32))
    }
}

fn validate_meter_and_ppq(
    beats_per_bar: u16,
    beat_unit: u16,
    ppq: u32,
) -> Result<(), SmpteHitpointError> {
    if beats_per_bar == 0 || beat_unit == 0 || !beat_unit.is_power_of_two() {
        return Err(SmpteHitpointError::InvalidTimeSignature {
            numerator: beats_per_bar,
            denominator: beat_unit,
        });
    }
    if ppq == 0 {
        return Err(SmpteHitpointError::InvalidPpq(ppq));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitpointResidual {
    pub hitpoint_id: u64,
    pub target_beat: f64,
    pub actual_seconds: f64,
    pub predicted_seconds: f64,
    pub error_ms: f64,
    pub error_frames: f64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UniformTempoFit {
    pub bpm: f64,
    pub anchor_seconds: f64,
    pub residuals: Vec<HitpointResidual>,
    pub max_abs_error_ms: f64,
    pub rms_error_ms: f64,
    pub matched_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PiecewiseTempoFit {
    pub tempo_map: TempoMap,
    pub min_segment_bpm: f64,
    pub max_segment_bpm: f64,
    pub max_abs_error_ms: f64,
    pub residuals: Vec<HitpointResidual>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoGridCandidate {
    pub bpm: f64,
    pub anchor_seconds: f64,
    pub matched_count: usize,
    pub rms_error_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoGridSearchResult {
    pub best: TempoGridCandidate,
    pub top_candidates: Vec<TempoGridCandidate>,
    pub total_hitpoints: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitpointAlignmentReport {
    pub residuals: Vec<HitpointResidual>,
    pub matched_count: usize,
    pub max_abs_error_ms: f64,
    pub rms_error_ms: f64,
}

pub fn solve_uniform_tempo(
    hitpoints: &[VideoHitpoint],
    policy: TempoRangePolicy,
    rate: SmpteFrameRate,
    tolerance_ms: f64,
) -> Result<UniformTempoFit, SmpteHitpointError> {
    policy.validate()?;
    if !tolerance_ms.is_finite() || tolerance_ms < 0.0 {
        return Err(SmpteHitpointError::InvalidSnapTolerance);
    }
    if hitpoints.is_empty() {
        return Err(SmpteHitpointError::NoHitpointsProvided);
    }
    let mut pairs: Vec<(&VideoHitpoint, f64)> = Vec::with_capacity(hitpoints.len());
    for hp in hitpoints {
        let beat = hp
            .target_beat
            .ok_or(SmpteHitpointError::MissingTargetBeat(hp.id))?;
        pairs.push((hp, beat));
    }
    if pairs.len() < 2 {
        return Err(SmpteHitpointError::TooFewHitpointsForFit);
    }
    pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
    for idx in 1..pairs.len() {
        if pairs[idx].1 <= pairs[idx - 1].1 {
            return Err(SmpteHitpointError::InvalidBeatOrder);
        }
    }

    let n = pairs.len() as f64;
    let sum_b: f64 = pairs.iter().map(|(_, b)| *b).sum();
    let sum_t: f64 = pairs.iter().map(|(hp, _)| hp.seconds).sum();
    let mean_b = sum_b / n;
    let mean_t = sum_t / n;

    let mut num = 0.0;
    let mut den = 0.0;
    for (hp, b) in &pairs {
        let db = *b - mean_b;
        let dt = hp.seconds - mean_t;
        num += db * dt;
        den += db * db;
    }
    if den <= f64::EPSILON || num <= 0.0 {
        return Err(SmpteHitpointError::InvalidTimeOrder);
    }
    let seconds_per_beat = num / den;
    let bpm = 60.0 / seconds_per_beat;
    if !bpm.is_finite() || bpm < policy.min_bpm || bpm > policy.max_bpm {
        return Err(SmpteHitpointError::InfeasibleTempoFit {
            required_bpm_millies: to_millies(bpm),
            min_bpm_millies: to_millies(policy.min_bpm),
            max_bpm_millies: to_millies(policy.max_bpm),
        });
    }
    let anchor_seconds = mean_t - seconds_per_beat * mean_b;

    let fps = rate.exact_fps();
    let mut residuals = Vec::with_capacity(pairs.len());
    let mut max_abs_error_ms = 0.0_f64;
    let mut sq_sum = 0.0_f64;
    let mut matched_count = 0usize;

    for (hp, beat) in pairs {
        let predicted_seconds = anchor_seconds + beat * seconds_per_beat;
        let error_ms = (hp.seconds - predicted_seconds) * 1000.0;
        let error_frames = (hp.seconds - predicted_seconds) * fps;
        let abs_ms = error_ms.abs();
        let within = abs_ms <= tolerance_ms;
        if within {
            matched_count += 1;
        }
        if abs_ms > max_abs_error_ms {
            max_abs_error_ms = abs_ms;
        }
        sq_sum += error_ms * error_ms;
        residuals.push(HitpointResidual {
            hitpoint_id: hp.id,
            target_beat: beat,
            actual_seconds: hp.seconds,
            predicted_seconds,
            error_ms,
            error_frames,
            within_tolerance: within,
        });
    }
    let rms_error_ms = (sq_sum / n).sqrt();
    Ok(UniformTempoFit {
        bpm,
        anchor_seconds,
        residuals,
        max_abs_error_ms,
        rms_error_ms,
        matched_count,
    })
}

pub fn solve_piecewise_tempo(
    hitpoints: &[VideoHitpoint],
    policy: TempoRangePolicy,
    rate: SmpteFrameRate,
    beats_per_bar: u16,
    beat_unit: u16,
    ppq: u32,
) -> Result<PiecewiseTempoFit, SmpteHitpointError> {
    policy.validate()?;
    validate_meter_and_ppq(beats_per_bar, beat_unit, ppq)?;
    if hitpoints.is_empty() {
        return Err(SmpteHitpointError::NoHitpointsProvided);
    }
    let mut pairs: Vec<(&VideoHitpoint, f64)> = Vec::with_capacity(hitpoints.len());
    for hp in hitpoints {
        let beat = hp
            .target_beat
            .ok_or(SmpteHitpointError::MissingTargetBeat(hp.id))?;
        pairs.push((hp, beat));
    }
    if pairs.len() < 2 {
        return Err(SmpteHitpointError::TooFewHitpointsForFit);
    }
    pairs.sort_by(|a, b| a.1.total_cmp(&b.1));
    for idx in 1..pairs.len() {
        if pairs[idx].1 <= pairs[idx - 1].1 {
            return Err(SmpteHitpointError::InvalidBeatOrder);
        }
        if pairs[idx].0.seconds <= pairs[idx - 1].0.seconds {
            return Err(SmpteHitpointError::InvalidTimeOrder);
        }
    }

    let mut segments = Vec::with_capacity(pairs.len() - 1);
    let mut min_seg_bpm = f64::INFINITY;
    let mut max_seg_bpm = f64::NEG_INFINITY;

    for idx in 0..(pairs.len() - 1) {
        let (hp0, b0) = pairs[idx];
        let (hp1, b1) = pairs[idx + 1];
        let delta_b = b1 - b0;
        let delta_t = hp1.seconds - hp0.seconds;
        let bpm = delta_b * 60.0 / delta_t;
        if !bpm.is_finite() || bpm < policy.min_bpm || bpm > policy.max_bpm {
            return Err(SmpteHitpointError::InfeasibleTempoFit {
                required_bpm_millies: to_millies(bpm),
                min_bpm_millies: to_millies(policy.min_bpm),
                max_bpm_millies: to_millies(policy.max_bpm),
            });
        }
        if bpm < min_seg_bpm {
            min_seg_bpm = bpm;
        }
        if bpm > max_seg_bpm {
            max_seg_bpm = bpm;
        }
        let is_last = idx + 2 == pairs.len();
        segments.push(TempoSegment {
            start_beat: b0,
            end_beat: if is_last { None } else { Some(b1) },
            bpm,
            start_seconds: hp0.seconds,
            end_seconds: if is_last { None } else { Some(hp1.seconds) },
        });
    }

    let tempo_map = TempoMap::from_segments(segments, beats_per_bar, beat_unit, ppq)?;
    let fps = rate.exact_fps();
    let mut residuals = Vec::with_capacity(pairs.len());
    let mut max_abs_error_ms = 0.0_f64;

    for (hp, beat) in pairs {
        let predicted_seconds = tempo_map.beat_to_seconds(beat)?;
        let error_ms = (hp.seconds - predicted_seconds) * 1000.0;
        let error_frames = (hp.seconds - predicted_seconds) * fps;
        let abs_ms = error_ms.abs();
        if abs_ms > max_abs_error_ms {
            max_abs_error_ms = abs_ms;
        }
        residuals.push(HitpointResidual {
            hitpoint_id: hp.id,
            target_beat: beat,
            actual_seconds: hp.seconds,
            predicted_seconds,
            error_ms,
            error_frames,
            within_tolerance: true,
        });
    }

    Ok(PiecewiseTempoFit {
        tempo_map,
        min_segment_bpm: min_seg_bpm,
        max_segment_bpm: max_seg_bpm,
        max_abs_error_ms,
        residuals,
    })
}

pub fn find_best_constant_tempo_grid_search(
    hitpoints: &[VideoHitpoint],
    policy: TempoRangePolicy,
    step_bpm: f64,
    tolerance_ms: f64,
    top_k: usize,
) -> Result<TempoGridSearchResult, SmpteHitpointError> {
    policy.validate()?;
    if !step_bpm.is_finite() || step_bpm <= 0.0 {
        return Err(SmpteHitpointError::InvalidStepBpm);
    }
    if !tolerance_ms.is_finite() || tolerance_ms < 0.0 {
        return Err(SmpteHitpointError::InvalidSnapTolerance);
    }
    if hitpoints.is_empty() {
        return Err(SmpteHitpointError::NoHitpointsProvided);
    }
    let mut sorted: Vec<&VideoHitpoint> = hitpoints.iter().collect();
    sorted.sort_by(|a, b| a.seconds.total_cmp(&b.seconds));
    let anchor_seconds = sorted[0].seconds;
    let total = sorted.len();

    let mut candidates: Vec<TempoGridCandidate> = Vec::new();
    let mut bpm = policy.min_bpm;
    let epsilon = step_bpm * 1e-6;
    while bpm <= policy.max_bpm + epsilon {
        let spb = 60.0 / bpm;
        let mut matched_count = 0usize;
        let mut sq_sum = 0.0_f64;
        for hp in &sorted {
            let rel_s = hp.seconds - anchor_seconds;
            let nearest_beat = (rel_s / spb).round();
            let err_ms = (rel_s - nearest_beat * spb) * 1000.0;
            if err_ms.abs() <= tolerance_ms {
                matched_count += 1;
            }
            sq_sum += err_ms * err_ms;
        }
        let rms_error_ms = (sq_sum / (total as f64)).sqrt();
        candidates.push(TempoGridCandidate {
            bpm,
            anchor_seconds,
            matched_count,
            rms_error_ms,
        });
        bpm += step_bpm;
    }

    candidates.sort_by(|a, b| {
        b.matched_count
            .cmp(&a.matched_count)
            .then_with(|| a.rms_error_ms.total_cmp(&b.rms_error_ms))
            .then_with(|| a.bpm.total_cmp(&b.bpm))
    });

    let best = candidates[0].clone();
    let keep = top_k.max(1).min(candidates.len());
    candidates.truncate(keep);

    Ok(TempoGridSearchResult {
        best,
        top_candidates: candidates,
        total_hitpoints: total,
    })
}

pub fn evaluate_hitpoint_alignment(
    hitpoints: &[VideoHitpoint],
    tempo_map: &TempoMap,
    rate: SmpteFrameRate,
    tolerance_ms: f64,
) -> Result<HitpointAlignmentReport, SmpteHitpointError> {
    if !tolerance_ms.is_finite() || tolerance_ms < 0.0 {
        return Err(SmpteHitpointError::InvalidSnapTolerance);
    }
    if hitpoints.is_empty() {
        return Err(SmpteHitpointError::NoHitpointsProvided);
    }
    let fps = rate.exact_fps();
    let mut residuals = Vec::with_capacity(hitpoints.len());
    let mut matched_count = 0usize;
    let mut max_abs_error_ms = 0.0_f64;
    let mut sq_sum = 0.0_f64;

    for hp in hitpoints {
        let target_beat = match hp.target_beat {
            Some(b) => b,
            None => tempo_map.seconds_to_beat(hp.seconds)?.round(),
        };
        let predicted_seconds = tempo_map.beat_to_seconds(target_beat)?;
        let error_ms = (hp.seconds - predicted_seconds) * 1000.0;
        let error_frames = (hp.seconds - predicted_seconds) * fps;
        let abs_ms = error_ms.abs();
        let within = abs_ms <= tolerance_ms;
        if within {
            matched_count += 1;
        }
        if abs_ms > max_abs_error_ms {
            max_abs_error_ms = abs_ms;
        }
        sq_sum += error_ms * error_ms;
        residuals.push(HitpointResidual {
            hitpoint_id: hp.id,
            target_beat,
            actual_seconds: hp.seconds,
            predicted_seconds,
            error_ms,
            error_frames,
            within_tolerance: within,
        });
    }
    let rms_error_ms = (sq_sum / (hitpoints.len() as f64)).sqrt();
    Ok(HitpointAlignmentReport {
        residuals,
        matched_count,
        max_abs_error_ms,
        rms_error_ms,
    })
}

#[cfg(test)]
mod tests;
