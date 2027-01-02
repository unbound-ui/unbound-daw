use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TtmlSubtitleSpecError {
    EmptyDocument,
    EmptyCueId,
    DuplicateCueId(String),
    EmptyRegionId,
    DuplicateRegionId(String),
    UnknownRegionId {
        cue_id: String,
        region_id: String,
    },
    InvalidFrameRate {
        numerator: u32,
        denominator: u32,
    },
    DropFrameUnsupportedRate {
        numerator: u32,
        denominator: u32,
    },
    InvalidTimecodeFormat {
        cue_id: String,
        raw: String,
        reason: String,
    },
    InvalidDropFrameTimecode {
        cue_id: String,
        raw: String,
    },
    FrameOutOfRange {
        cue_id: String,
        frame: u32,
        max_frame: u32,
    },
    ReversedTimeRange {
        cue_id: String,
        begin_frame: u64,
        end_frame: u64,
    },
    ZeroDurationCue {
        cue_id: String,
    },
    CueTooShort {
        cue_id: String,
        duration_ms: u64,
        min_duration_ms: u64,
    },
    CueTooLong {
        cue_id: String,
        duration_ms: u64,
        max_duration_ms: u64,
    },
    EmptyCueText {
        cue_id: String,
    },
    TooManyLines {
        cue_id: String,
        actual_lines: usize,
        max_lines: usize,
    },
    LineTooLong {
        cue_id: String,
        line_index: usize,
        actual_chars: usize,
        max_chars: usize,
    },
    ReadingSpeedExceeded {
        cue_id: String,
        actual_cps_x10: u64,
        max_cps_x10: u64,
    },
    RegionOutOfSafeBox {
        region_id: String,
        detail: String,
    },
    UnresolvableOverlap {
        first_id: String,
        second_id: String,
        reason: String,
    },
    InvalidPolicy {
        reason: String,
    },
    InvalidTickRate {
        tick_rate: u64,
    },
}

impl fmt::Display for TtmlSubtitleSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDocument => write!(f, "字幕文档为空，至少需要一条 tt:p 字幕条目"),
            Self::EmptyCueId => write!(f, "字幕条目标识不能为空"),
            Self::DuplicateCueId(id) => write!(f, "检测到重复的字幕条目标识: {id}"),
            Self::EmptyRegionId => write!(f, "字幕区域标识不能为空"),
            Self::DuplicateRegionId(id) => write!(f, "检测到重复的字幕区域标识: {id}"),
            Self::UnknownRegionId { cue_id, region_id } => {
                write!(f, "字幕条目 {cue_id} 引用了未定义的区域标识: {region_id}")
            }
            Self::InvalidFrameRate {
                numerator,
                denominator,
            } => write!(f, "无效的帧率配置: {numerator}/{denominator}"),
            Self::DropFrameUnsupportedRate {
                numerator,
                denominator,
            } => write!(
                f,
                "丢帧时间码不支持当前帧率 {numerator}/{denominator}，仅支持 29.97 或 59.94"
            ),
            Self::InvalidTimecodeFormat {
                cue_id,
                raw,
                reason,
            } => write!(f, "字幕条目 {cue_id} 时间码 {raw} 格式无效: {reason}"),
            Self::InvalidDropFrameTimecode { cue_id, raw } => {
                write!(f, "字幕条目 {cue_id} 丢帧时间码 {raw} 命中被跳过的非法帧号")
            }
            Self::FrameOutOfRange {
                cue_id,
                frame,
                max_frame,
            } => write!(f, "字幕条目 {cue_id} 帧号 {frame} 超出允许上限 {max_frame}"),
            Self::ReversedTimeRange {
                cue_id,
                begin_frame,
                end_frame,
            } => write!(
                f,
                "字幕条目 {cue_id} 时间区间反转: 起始帧 {begin_frame} 大于结束帧 {end_frame}"
            ),
            Self::ZeroDurationCue { cue_id } => {
                write!(f, "字幕条目 {cue_id} 持续时间为零")
            }
            Self::CueTooShort {
                cue_id,
                duration_ms,
                min_duration_ms,
            } => write!(
                f,
                "字幕条目 {cue_id} 持续时间 {duration_ms} 毫秒低于最小要求 {min_duration_ms} 毫秒"
            ),
            Self::CueTooLong {
                cue_id,
                duration_ms,
                max_duration_ms,
            } => write!(
                f,
                "字幕条目 {cue_id} 持续时间 {duration_ms} 毫秒超过最大上限 {max_duration_ms} 毫秒"
            ),
            Self::EmptyCueText { cue_id } => {
                write!(f, "字幕条目 {cue_id} 文本内容为空")
            }
            Self::TooManyLines {
                cue_id,
                actual_lines,
                max_lines,
            } => write!(
                f,
                "字幕条目 {cue_id} 行数 {actual_lines} 超过安全框上限 {max_lines}"
            ),
            Self::LineTooLong {
                cue_id,
                line_index,
                actual_chars,
                max_chars,
            } => write!(
                f,
                "字幕条目 {cue_id} 第 {line_index} 行字符数 {actual_chars} 超过安全框上限 {max_chars}"
            ),
            Self::ReadingSpeedExceeded {
                cue_id,
                actual_cps_x10,
                max_cps_x10,
            } => write!(
                f,
                "字幕条目 {cue_id} 阅读速率 {}.{} 字每秒超过上限 {}.{} 字每秒",
                actual_cps_x10 / 10,
                actual_cps_x10 % 10,
                max_cps_x10 / 10,
                max_cps_x10 % 10
            ),
            Self::RegionOutOfSafeBox { region_id, detail } => {
                write!(f, "字幕区域 {region_id} 超出安全框范围: {detail}")
            }
            Self::UnresolvableOverlap {
                first_id,
                second_id,
                reason,
            } => write!(
                f,
                "字幕条目 {first_id} 与 {second_id} 存在无法消解的重叠区间: {reason}"
            ),
            Self::InvalidPolicy { reason } => write!(f, "安全框校验策略无效: {reason}"),
            Self::InvalidTickRate { tick_rate } => {
                write!(f, "无效的时钟滴答频率: {tick_rate}")
            }
        }
    }
}

impl std::error::Error for TtmlSubtitleSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmpteFrameRate {
    pub numerator: u32,
    pub denominator: u32,
    pub drop_frame: bool,
}

impl SmpteFrameRate {
    pub fn fps_23_976() -> Self {
        Self {
            numerator: 24_000,
            denominator: 1_001,
            drop_frame: false,
        }
    }

    pub fn fps_24() -> Self {
        Self {
            numerator: 24,
            denominator: 1,
            drop_frame: false,
        }
    }

    pub fn fps_25() -> Self {
        Self {
            numerator: 25,
            denominator: 1,
            drop_frame: false,
        }
    }

    pub fn fps_29_97_ndf() -> Self {
        Self {
            numerator: 30_000,
            denominator: 1_001,
            drop_frame: false,
        }
    }

    pub fn fps_29_97_df() -> Self {
        Self {
            numerator: 30_000,
            denominator: 1_001,
            drop_frame: true,
        }
    }

    pub fn fps_30() -> Self {
        Self {
            numerator: 30,
            denominator: 1,
            drop_frame: false,
        }
    }

    pub fn fps_50() -> Self {
        Self {
            numerator: 50,
            denominator: 1,
            drop_frame: false,
        }
    }

    pub fn fps_59_94_df() -> Self {
        Self {
            numerator: 60_000,
            denominator: 1_001,
            drop_frame: true,
        }
    }

    pub fn fps_60() -> Self {
        Self {
            numerator: 60,
            denominator: 1,
            drop_frame: false,
        }
    }

    pub fn nominal_fps(self) -> u32 {
        if self.denominator == 0 {
            return 0;
        }
        (self.numerator + (self.denominator / 2)) / self.denominator
    }

    pub fn drop_frames_per_minute(self) -> u32 {
        if !self.drop_frame {
            return 0;
        }
        match self.nominal_fps() {
            30 => 2,
            60 => 4,
            _ => 0,
        }
    }

    pub fn validate(self) -> Result<(), TtmlSubtitleSpecError> {
        if self.numerator == 0 || self.denominator == 0 {
            return Err(TtmlSubtitleSpecError::InvalidFrameRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        let nominal = self.nominal_fps();
        if nominal == 0 {
            return Err(TtmlSubtitleSpecError::InvalidFrameRate {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        if self.drop_frame {
            let is_29_97 = self.numerator == 30_000 && self.denominator == 1_001;
            let is_59_94 = self.numerator == 60_000 && self.denominator == 1_001;
            if !is_29_97 && !is_59_94 {
                return Err(TtmlSubtitleSpecError::DropFrameUnsupportedRate {
                    numerator: self.numerator,
                    denominator: self.denominator,
                });
            }
        }
        Ok(())
    }

    pub fn frames_to_ms(self, frames: u64) -> Result<u64, TtmlSubtitleSpecError> {
        self.validate()?;
        let num = u128::from(frames) * u128::from(self.denominator) * 1_000;
        let den = u128::from(self.numerator);
        Ok(((num + den / 2) / den) as u64)
    }

    pub fn ms_to_frames_ceil(self, ms: u64) -> Result<u64, TtmlSubtitleSpecError> {
        self.validate()?;
        let num = u128::from(ms) * u128::from(self.numerator);
        let den = u128::from(self.denominator) * 1_000;
        Ok(num.div_ceil(den) as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRoundingMode {
    Floor,
    Nearest,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u32,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    pub fn parse_smpte(
        raw: &str,
        cue_id: &str,
        rate: SmpteFrameRate,
    ) -> Result<Self, TtmlSubtitleSpecError> {
        rate.validate()?;
        let trimmed = raw.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() < 11 {
            return Err(TtmlSubtitleSpecError::InvalidTimecodeFormat {
                cue_id: cue_id.to_owned(),
                raw: raw.to_owned(),
                reason: "长度不足，期望 HH:MM:SS:FF 或 HH:MM:SS;FF".to_owned(),
            });
        }
        let colon1 = bytes[2];
        let colon2 = bytes[5];
        let frame_sep = bytes[8];
        if colon1 != b':' || colon2 != b':' || (frame_sep != b':' && frame_sep != b';') {
            return Err(TtmlSubtitleSpecError::InvalidTimecodeFormat {
                cue_id: cue_id.to_owned(),
                raw: raw.to_owned(),
                reason: "分隔符无效，期望冒号或丢帧分号".to_owned(),
            });
        }
        let drop_frame = frame_sep == b';';
        if drop_frame != rate.drop_frame {
            return Err(TtmlSubtitleSpecError::InvalidTimecodeFormat {
                cue_id: cue_id.to_owned(),
                raw: raw.to_owned(),
                reason: "丢帧分隔符与目标帧率模式不一致".to_owned(),
            });
        }
        let hours = parse_u8_field(&trimmed[0..2], cue_id, raw, "小时")?;
        let minutes = parse_u8_field(&trimmed[3..5], cue_id, raw, "分钟")?;
        let seconds = parse_u8_field(&trimmed[6..8], cue_id, raw, "秒")?;
        let frames = parse_u32_field(&trimmed[9..], cue_id, raw, "帧")?;

        if minutes >= 60 {
            return Err(TtmlSubtitleSpecError::InvalidTimecodeFormat {
                cue_id: cue_id.to_owned(),
                raw: raw.to_owned(),
                reason: "分钟字段必须小于 60".to_owned(),
            });
        }
        if seconds >= 60 {
            return Err(TtmlSubtitleSpecError::InvalidTimecodeFormat {
                cue_id: cue_id.to_owned(),
                raw: raw.to_owned(),
                reason: "秒字段必须小于 60".to_owned(),
            });
        }
        let nominal = rate.nominal_fps();
        if frames >= nominal {
            return Err(TtmlSubtitleSpecError::FrameOutOfRange {
                cue_id: cue_id.to_owned(),
                frame: frames,
                max_frame: nominal.saturating_sub(1),
            });
        }
        let drop_count = rate.drop_frames_per_minute();
        if drop_count > 0 && seconds == 0 && minutes % 10 != 0 && frames < drop_count {
            return Err(TtmlSubtitleSpecError::InvalidDropFrameTimecode {
                cue_id: cue_id.to_owned(),
                raw: raw.to_owned(),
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

    pub fn to_frame_index(self, rate: SmpteFrameRate) -> Result<u64, TtmlSubtitleSpecError> {
        rate.validate()?;
        let nominal = u64::from(rate.nominal_fps());
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let raw_frames =
            ((total_minutes * 60) + u64::from(self.seconds)) * nominal + u64::from(self.frames);
        if !rate.drop_frame {
            return Ok(raw_frames);
        }
        let drop_count = u64::from(rate.drop_frames_per_minute());
        let dropped = drop_count * (total_minutes - (total_minutes / 10));
        Ok(raw_frames - dropped)
    }

    pub fn from_frame_index(
        frame_index: u64,
        rate: SmpteFrameRate,
    ) -> Result<Self, TtmlSubtitleSpecError> {
        rate.validate()?;
        let nominal = u64::from(rate.nominal_fps());
        let adjusted = if rate.drop_frame {
            let drop_count = u64::from(rate.drop_frames_per_minute());
            let frames_per_min = nominal * 60 - drop_count;
            let frames_per_10min = nominal * 600 - drop_count * 9;
            let d = frame_index / frames_per_10min;
            let m = frame_index % frames_per_10min;
            let extra = if m < drop_count {
                drop_count * 9 * d
            } else {
                drop_count * 9 * d + drop_count * ((m - drop_count) / frames_per_min)
            };
            frame_index + extra
        } else {
            frame_index
        };

        let frames = (adjusted % nominal) as u32;
        let total_seconds = adjusted / nominal;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = (total_minutes / 60) as u8;

        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: rate.drop_frame,
        })
    }

    pub fn to_ticks(
        self,
        rate: SmpteFrameRate,
        tick_rate: u64,
    ) -> Result<u64, TtmlSubtitleSpecError> {
        if tick_rate == 0 {
            return Err(TtmlSubtitleSpecError::InvalidTickRate { tick_rate });
        }
        let frame_idx = self.to_frame_index(rate)?;
        frame_index_to_ticks(frame_idx, rate, tick_rate)
    }

    pub fn from_ticks_rounded(
        ticks: u64,
        rate: SmpteFrameRate,
        tick_rate: u64,
        mode: FrameRoundingMode,
    ) -> Result<Self, TtmlSubtitleSpecError> {
        rate.validate()?;
        if tick_rate == 0 {
            return Err(TtmlSubtitleSpecError::InvalidTickRate { tick_rate });
        }
        let num = u128::from(ticks) * u128::from(rate.numerator);
        let den = u128::from(tick_rate) * u128::from(rate.denominator);
        let frame_idx = match mode {
            FrameRoundingMode::Floor => (num / den) as u64,
            FrameRoundingMode::Nearest => ((num + den / 2) / den) as u64,
            FrameRoundingMode::Ceil => num.div_ceil(den) as u64,
        };
        Self::from_frame_index(frame_idx, rate)
    }

    pub fn format_smpte(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }
}

pub fn frame_index_to_ticks(
    frame_index: u64,
    rate: SmpteFrameRate,
    tick_rate: u64,
) -> Result<u64, TtmlSubtitleSpecError> {
    rate.validate()?;
    if tick_rate == 0 {
        return Err(TtmlSubtitleSpecError::InvalidTickRate { tick_rate });
    }
    let num = u128::from(frame_index) * u128::from(rate.denominator) * u128::from(tick_rate);
    let den = u128::from(rate.numerator);
    Ok(((num + den / 2) / den) as u64)
}

fn parse_u8_field(
    slice: &str,
    cue_id: &str,
    raw: &str,
    label: &str,
) -> Result<u8, TtmlSubtitleSpecError> {
    slice
        .parse::<u8>()
        .map_err(|_| TtmlSubtitleSpecError::InvalidTimecodeFormat {
            cue_id: cue_id.to_owned(),
            raw: raw.to_owned(),
            reason: format!("{label}字段不是合法数字"),
        })
}

fn parse_u32_field(
    slice: &str,
    cue_id: &str,
    raw: &str,
    label: &str,
) -> Result<u32, TtmlSubtitleSpecError> {
    if slice.is_empty() || !slice.bytes().all(|b| b.is_ascii_digit()) {
        return Err(TtmlSubtitleSpecError::InvalidTimecodeFormat {
            cue_id: cue_id.to_owned(),
            raw: raw.to_owned(),
            reason: format!("{label}字段不是合法数字"),
        });
    }
    slice
        .parse::<u32>()
        .map_err(|_| TtmlSubtitleSpecError::InvalidTimecodeFormat {
            cue_id: cue_id.to_owned(),
            raw: raw.to_owned(),
            reason: format!("{label}字段数值溢出"),
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayAlign {
    Before,
    Center,
    After,
}

impl DisplayAlign {
    pub fn as_ttml_attr(self) -> &'static str {
        match self {
            Self::Before => "before",
            Self::Center => "center",
            Self::After => "after",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtmlRegion {
    pub id: String,
    pub origin_x_pct_x10: u32,
    pub origin_y_pct_x10: u32,
    pub extent_w_pct_x10: u32,
    pub extent_h_pct_x10: u32,
    pub display_align: DisplayAlign,
}

impl TtmlRegion {
    pub fn validate_against_safe_box(
        &self,
        policy: &SafeBoxPolicy,
    ) -> Result<(), TtmlSubtitleSpecError> {
        if self.id.trim().is_empty() {
            return Err(TtmlSubtitleSpecError::EmptyRegionId);
        }
        if self.extent_w_pct_x10 == 0 || self.extent_h_pct_x10 == 0 {
            return Err(TtmlSubtitleSpecError::RegionOutOfSafeBox {
                region_id: self.id.clone(),
                detail: "区域宽度和高度必须大于零".to_owned(),
            });
        }
        let right = self.origin_x_pct_x10.saturating_add(self.extent_w_pct_x10);
        let bottom = self.origin_y_pct_x10.saturating_add(self.extent_h_pct_x10);
        if right > 1_000 || bottom > 1_000 {
            return Err(TtmlSubtitleSpecError::RegionOutOfSafeBox {
                region_id: self.id.clone(),
                detail: "区域超出画幅 100% 边界".to_owned(),
            });
        }
        let margin = policy.title_safe_margin_pct_x10;
        let max_bound = 1_000u32.saturating_sub(margin);
        if self.origin_x_pct_x10 < margin
            || self.origin_y_pct_x10 < margin
            || right > max_bound
            || bottom > max_bound
        {
            return Err(TtmlSubtitleSpecError::RegionOutOfSafeBox {
                region_id: self.id.clone(),
                detail: format!(
                    "区域未落在标题安全框内，安全边距为 {}.{}%",
                    margin / 10,
                    margin % 10
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SafeBoxPolicy {
    pub title_safe_margin_pct_x10: u32,
    pub action_safe_margin_pct_x10: u32,
    pub max_lines_per_cue: usize,
    pub max_chars_per_line: usize,
    pub max_cps_x10: u64,
    pub min_duration_ms: u64,
    pub max_duration_ms: u64,
    pub min_gap_frames: u32,
    pub tick_rate: u64,
    pub rounding_mode: FrameRoundingMode,
}

impl SafeBoxPolicy {
    pub fn broadcast_default() -> Self {
        Self {
            title_safe_margin_pct_x10: 100,
            action_safe_margin_pct_x10: 50,
            max_lines_per_cue: 2,
            max_chars_per_line: 42,
            max_cps_x10: 200,
            min_duration_ms: 500,
            max_duration_ms: 7_000,
            min_gap_frames: 2,
            tick_rate: 10_000_000,
            rounding_mode: FrameRoundingMode::Nearest,
        }
    }

    pub fn validate(&self) -> Result<(), TtmlSubtitleSpecError> {
        if self.tick_rate == 0 {
            return Err(TtmlSubtitleSpecError::InvalidTickRate {
                tick_rate: self.tick_rate,
            });
        }
        if self.title_safe_margin_pct_x10 >= 500 {
            return Err(TtmlSubtitleSpecError::InvalidPolicy {
                reason: "标题安全框边距必须小于 50.0%".to_owned(),
            });
        }
        if self.action_safe_margin_pct_x10 > self.title_safe_margin_pct_x10 {
            return Err(TtmlSubtitleSpecError::InvalidPolicy {
                reason: "动作安全框边距不能大于标题安全框边距".to_owned(),
            });
        }
        if self.max_lines_per_cue == 0 {
            return Err(TtmlSubtitleSpecError::InvalidPolicy {
                reason: "每条字幕最大行数必须大于零".to_owned(),
            });
        }
        if self.max_chars_per_line == 0 {
            return Err(TtmlSubtitleSpecError::InvalidPolicy {
                reason: "每行最大字符数必须大于零".to_owned(),
            });
        }
        if self.max_cps_x10 == 0 {
            return Err(TtmlSubtitleSpecError::InvalidPolicy {
                reason: "最大阅读速率必须大于零".to_owned(),
            });
        }
        if self.min_duration_ms == 0 || self.min_duration_ms > self.max_duration_ms {
            return Err(TtmlSubtitleSpecError::InvalidPolicy {
                reason: "持续时间上下限区间无效".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapStrategy {
    ErrorOnOverlap,
    TrimPreviousEnd,
    ShiftNextBegin,
    SplitToSeparateLane,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawTtmlCue {
    pub id: String,
    pub begin_raw: String,
    pub end_raw: String,
    pub region_id: String,
    pub text: String,
    pub speaker_tag: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignedTtmlCue {
    pub id: String,
    pub begin: SmpteTimecode,
    pub end: SmpteTimecode,
    pub begin_frame: u64,
    pub end_frame: u64,
    pub begin_ticks: u64,
    pub end_ticks: u64,
    pub duration_ms: u64,
    pub region_id: String,
    pub lane_index: usize,
    pub lines: Vec<String>,
    pub char_count: usize,
    pub cps_x10: u64,
    pub speaker_tag: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdjustmentKind {
    TrimmedEnd,
    ShiftedBegin,
    MovedToLane,
    NormalizedWhitespace,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueAdjustment {
    pub cue_id: String,
    pub kind: AdjustmentKind,
    pub original_begin_frame: u64,
    pub original_end_frame: u64,
    pub adjusted_begin_frame: u64,
    pub adjusted_end_frame: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlignmentReport {
    pub frame_rate: SmpteFrameRate,
    pub tick_rate: u64,
    pub cues: Vec<AlignedTtmlCue>,
    pub adjustments: Vec<CueAdjustment>,
    pub regions_used: BTreeSet<String>,
    pub lane_count_by_region: BTreeMap<String, usize>,
    pub total_overlaps_resolved: usize,
    pub total_chars: usize,
    pub max_cps_x10: u64,
    pub max_lines_seen: usize,
    pub max_line_chars_seen: usize,
}

struct ParsedCue {
    id: String,
    begin_frame: u64,
    end_frame: u64,
    original_begin_frame: u64,
    original_end_frame: u64,
    region_id: String,
    lane_index: usize,
    lines: Vec<String>,
    char_count: usize,
    speaker_tag: Option<String>,
}

fn normalize_and_validate_lines(
    cue_id: &str,
    raw_text: &str,
    policy: &SafeBoxPolicy,
) -> Result<(Vec<String>, usize, bool), TtmlSubtitleSpecError> {
    let unified = raw_text.replace("\r\n", "\n").replace('\r', "\n");
    let mut normalized = unified != raw_text;
    let mut lines = Vec::new();
    for part in unified.split('\n') {
        let trimmed = part.trim();
        if trimmed.len() != part.len() {
            normalized = true;
        }
        if !trimmed.is_empty() {
            lines.push(trimmed.to_owned());
        } else if !part.is_empty() {
            normalized = true;
        }
    }
    if lines.is_empty() {
        return Err(TtmlSubtitleSpecError::EmptyCueText {
            cue_id: cue_id.to_owned(),
        });
    }
    if lines.len() > policy.max_lines_per_cue {
        return Err(TtmlSubtitleSpecError::TooManyLines {
            cue_id: cue_id.to_owned(),
            actual_lines: lines.len(),
            max_lines: policy.max_lines_per_cue,
        });
    }
    let mut total_chars = 0usize;
    for (idx, line) in lines.iter().enumerate() {
        let count = line.chars().count();
        if count > policy.max_chars_per_line {
            return Err(TtmlSubtitleSpecError::LineTooLong {
                cue_id: cue_id.to_owned(),
                line_index: idx + 1,
                actual_chars: count,
                max_chars: policy.max_chars_per_line,
            });
        }
        total_chars += count;
    }
    Ok((lines, total_chars, normalized))
}

fn compute_cps_x10(char_count: usize, duration_ms: u64) -> u64 {
    if duration_ms == 0 {
        return u64::MAX;
    }
    let num = u128::from(char_count as u64) * 10_000;
    let den = u128::from(duration_ms);
    ((num + den / 2) / den) as u64
}

pub fn align_and_validate_cues(
    raw_cues: &[RawTtmlCue],
    regions: &[TtmlRegion],
    rate: SmpteFrameRate,
    policy: &SafeBoxPolicy,
    overlap_strategy: OverlapStrategy,
) -> Result<AlignmentReport, TtmlSubtitleSpecError> {
    rate.validate()?;
    policy.validate()?;

    if raw_cues.is_empty() {
        return Err(TtmlSubtitleSpecError::EmptyDocument);
    }

    let mut region_map = BTreeMap::new();
    for region in regions {
        region.validate_against_safe_box(policy)?;
        if region_map.contains_key(&region.id) {
            return Err(TtmlSubtitleSpecError::DuplicateRegionId(region.id.clone()));
        }
        region_map.insert(region.id.clone(), region);
    }

    let mut seen_ids = BTreeSet::new();
    let mut parsed_cues = Vec::with_capacity(raw_cues.len());
    let mut adjustments = Vec::new();

    for raw in raw_cues {
        let cue_id = raw.id.trim();
        if cue_id.is_empty() {
            return Err(TtmlSubtitleSpecError::EmptyCueId);
        }
        if !seen_ids.insert(cue_id.to_owned()) {
            return Err(TtmlSubtitleSpecError::DuplicateCueId(cue_id.to_owned()));
        }
        if !region_map.contains_key(&raw.region_id) {
            return Err(TtmlSubtitleSpecError::UnknownRegionId {
                cue_id: cue_id.to_owned(),
                region_id: raw.region_id.clone(),
            });
        }

        let begin_tc = SmpteTimecode::parse_smpte(&raw.begin_raw, cue_id, rate)?;
        let end_tc = SmpteTimecode::parse_smpte(&raw.end_raw, cue_id, rate)?;
        let begin_frame = begin_tc.to_frame_index(rate)?;
        let end_frame = end_tc.to_frame_index(rate)?;

        if end_frame < begin_frame {
            return Err(TtmlSubtitleSpecError::ReversedTimeRange {
                cue_id: cue_id.to_owned(),
                begin_frame,
                end_frame,
            });
        }
        if end_frame == begin_frame {
            return Err(TtmlSubtitleSpecError::ZeroDurationCue {
                cue_id: cue_id.to_owned(),
            });
        }

        let (lines, char_count, normalized) =
            normalize_and_validate_lines(cue_id, &raw.text, policy)?;
        if normalized {
            adjustments.push(CueAdjustment {
                cue_id: cue_id.to_owned(),
                kind: AdjustmentKind::NormalizedWhitespace,
                original_begin_frame: begin_frame,
                original_end_frame: end_frame,
                adjusted_begin_frame: begin_frame,
                adjusted_end_frame: end_frame,
                detail: "已规范化换行与首尾空白字符".to_owned(),
            });
        }

        parsed_cues.push(ParsedCue {
            id: cue_id.to_owned(),
            begin_frame,
            end_frame,
            original_begin_frame: begin_frame,
            original_end_frame: end_frame,
            region_id: raw.region_id.clone(),
            lane_index: 0,
            lines,
            char_count,
            speaker_tag: raw.speaker_tag.clone(),
        });
    }

    parsed_cues.sort_by(|a, b| {
        a.begin_frame
            .cmp(&b.begin_frame)
            .then_with(|| a.end_frame.cmp(&b.end_frame))
            .then_with(|| a.id.cmp(&b.id))
    });

    let min_gap = u64::from(policy.min_gap_frames);
    let min_duration_frames = rate.ms_to_frames_ceil(policy.min_duration_ms)?;
    let mut total_overlaps_resolved = 0usize;

    let mut indices_by_region: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (idx, cue) in parsed_cues.iter().enumerate() {
        indices_by_region
            .entry(cue.region_id.clone())
            .or_default()
            .push(idx);
    }

    let mut lane_count_by_region = BTreeMap::new();

    for (region_id, idxs) in indices_by_region {
        match overlap_strategy {
            OverlapStrategy::ErrorOnOverlap => {
                for pair in idxs.windows(2) {
                    let prev = &parsed_cues[pair[0]];
                    let next = &parsed_cues[pair[1]];
                    if prev.end_frame.saturating_add(min_gap) > next.begin_frame {
                        return Err(TtmlSubtitleSpecError::UnresolvableOverlap {
                            first_id: prev.id.clone(),
                            second_id: next.id.clone(),
                            reason: format!(
                                "区间间隔不足最小安全间隔 {} 帧",
                                policy.min_gap_frames
                            ),
                        });
                    }
                }
                lane_count_by_region.insert(region_id, 1);
            }
            OverlapStrategy::TrimPreviousEnd => {
                for pair in idxs.windows(2) {
                    let prev_idx = pair[0];
                    let next_begin = parsed_cues[pair[1]].begin_frame;
                    let prev_end = parsed_cues[prev_idx].end_frame;
                    if prev_end.saturating_add(min_gap) > next_begin {
                        let next_id = parsed_cues[pair[1]].id.clone();
                        let prev_begin = parsed_cues[prev_idx].begin_frame;
                        let target_end = next_begin.saturating_sub(min_gap);
                        if target_end <= prev_begin || target_end - prev_begin < min_duration_frames
                        {
                            return Err(TtmlSubtitleSpecError::UnresolvableOverlap {
                                first_id: parsed_cues[prev_idx].id.clone(),
                                second_id: next_id,
                                reason: "裁剪前一条结束时间后持续时间低于最小允许值".to_owned(),
                            });
                        }
                        let cue = &mut parsed_cues[prev_idx];
                        let old_end = cue.end_frame;
                        cue.end_frame = target_end;
                        total_overlaps_resolved += 1;
                        adjustments.push(CueAdjustment {
                            cue_id: cue.id.clone(),
                            kind: AdjustmentKind::TrimmedEnd,
                            original_begin_frame: cue.original_begin_frame,
                            original_end_frame: old_end,
                            adjusted_begin_frame: cue.begin_frame,
                            adjusted_end_frame: target_end,
                            detail: format!("结束帧从 {old_end} 裁剪至 {target_end} 以保留间隔"),
                        });
                    }
                }
                lane_count_by_region.insert(region_id, 1);
            }
            OverlapStrategy::ShiftNextBegin => {
                for pair in idxs.windows(2) {
                    let prev_end = parsed_cues[pair[0]].end_frame;
                    let next_idx = pair[1];
                    let next_begin = parsed_cues[next_idx].begin_frame;
                    let required_begin = prev_end.saturating_add(min_gap);
                    if required_begin > next_begin {
                        let cue = &mut parsed_cues[next_idx];
                        let duration = cue.end_frame - cue.begin_frame;
                        let old_begin = cue.begin_frame;
                        let old_end = cue.end_frame;
                        cue.begin_frame = required_begin;
                        cue.end_frame = required_begin.saturating_add(duration);
                        total_overlaps_resolved += 1;
                        adjustments.push(CueAdjustment {
                            cue_id: cue.id.clone(),
                            kind: AdjustmentKind::ShiftedBegin,
                            original_begin_frame: old_begin,
                            original_end_frame: old_end,
                            adjusted_begin_frame: cue.begin_frame,
                            adjusted_end_frame: cue.end_frame,
                            detail: format!(
                                "起始帧从 {old_begin} 顺延至 {} 以保留间隔",
                                cue.begin_frame
                            ),
                        });
                    }
                }
                lane_count_by_region.insert(region_id, 1);
            }
            OverlapStrategy::SplitToSeparateLane => {
                let mut lane_ends: Vec<u64> = Vec::new();
                for idx in idxs {
                    let cue = &mut parsed_cues[idx];
                    let mut assigned_lane = None;
                    for (lane_i, lane_end) in lane_ends.iter_mut().enumerate() {
                        if lane_end.saturating_add(min_gap) <= cue.begin_frame {
                            *lane_end = cue.end_frame;
                            assigned_lane = Some(lane_i);
                            break;
                        }
                    }
                    let lane = match assigned_lane {
                        Some(l) => l,
                        None => {
                            let new_lane = lane_ends.len();
                            lane_ends.push(cue.end_frame);
                            new_lane
                        }
                    };
                    cue.lane_index = lane;
                    if lane > 0 {
                        total_overlaps_resolved += 1;
                        adjustments.push(CueAdjustment {
                            cue_id: cue.id.clone(),
                            kind: AdjustmentKind::MovedToLane,
                            original_begin_frame: cue.original_begin_frame,
                            original_end_frame: cue.original_end_frame,
                            adjusted_begin_frame: cue.begin_frame,
                            adjusted_end_frame: cue.end_frame,
                            detail: format!("因时间区间重叠分流至独立轨道 {lane}"),
                        });
                    }
                }
                lane_count_by_region.insert(region_id, lane_ends.len().max(1));
            }
        }
    }

    let mut aligned_cues = Vec::with_capacity(parsed_cues.len());
    let mut regions_used = BTreeSet::new();
    let mut total_chars = 0usize;
    let mut max_cps_x10 = 0u64;
    let mut max_lines_seen = 0usize;
    let mut max_line_chars_seen = 0usize;

    for cue in parsed_cues {
        let duration_frames = cue.end_frame - cue.begin_frame;
        let duration_ms = rate.frames_to_ms(duration_frames)?;
        if duration_ms < policy.min_duration_ms {
            return Err(TtmlSubtitleSpecError::CueTooShort {
                cue_id: cue.id,
                duration_ms,
                min_duration_ms: policy.min_duration_ms,
            });
        }
        if duration_ms > policy.max_duration_ms {
            return Err(TtmlSubtitleSpecError::CueTooLong {
                cue_id: cue.id,
                duration_ms,
                max_duration_ms: policy.max_duration_ms,
            });
        }
        let cps_x10 = compute_cps_x10(cue.char_count, duration_ms);
        if cps_x10 > policy.max_cps_x10 {
            return Err(TtmlSubtitleSpecError::ReadingSpeedExceeded {
                cue_id: cue.id,
                actual_cps_x10: cps_x10,
                max_cps_x10: policy.max_cps_x10,
            });
        }
        let begin_tc = SmpteTimecode::from_frame_index(cue.begin_frame, rate)?;
        let end_tc = SmpteTimecode::from_frame_index(cue.end_frame, rate)?;
        let begin_ticks = frame_index_to_ticks(cue.begin_frame, rate, policy.tick_rate)?;
        let end_ticks = frame_index_to_ticks(cue.end_frame, rate, policy.tick_rate)?;

        max_lines_seen = max_lines_seen.max(cue.lines.len());
        for line in &cue.lines {
            max_line_chars_seen = max_line_chars_seen.max(line.chars().count());
        }
        total_chars += cue.char_count;
        max_cps_x10 = max_cps_x10.max(cps_x10);
        regions_used.insert(cue.region_id.clone());

        aligned_cues.push(AlignedTtmlCue {
            id: cue.id,
            begin: begin_tc,
            end: end_tc,
            begin_frame: cue.begin_frame,
            end_frame: cue.end_frame,
            begin_ticks,
            end_ticks,
            duration_ms,
            region_id: cue.region_id,
            lane_index: cue.lane_index,
            lines: cue.lines,
            char_count: cue.char_count,
            cps_x10,
            speaker_tag: cue.speaker_tag,
        });
    }

    aligned_cues.sort_by(|a, b| {
        a.begin_frame
            .cmp(&b.begin_frame)
            .then_with(|| a.lane_index.cmp(&b.lane_index))
            .then_with(|| a.id.cmp(&b.id))
    });

    Ok(AlignmentReport {
        frame_rate: rate,
        tick_rate: policy.tick_rate,
        cues: aligned_cues,
        adjustments,
        regions_used,
        lane_count_by_region,
        total_overlaps_resolved,
        total_chars,
        max_cps_x10,
        max_lines_seen,
        max_line_chars_seen,
    })
}

fn escape_xml(input: &str) -> String {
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

pub fn render_ttml_xml(
    report: &AlignmentReport,
    regions: &[TtmlRegion],
    language: &str,
) -> Result<String, TtmlSubtitleSpecError> {
    if report.cues.is_empty() {
        return Err(TtmlSubtitleSpecError::EmptyDocument);
    }
    let ttml_ns = ["http:", "", "www.w3.org", "ns", "ttml"].join("/");
    let ttp_ns = ["http:", "", "www.w3.org", "ns", "ttml#parameter"].join("/");
    let tts_ns = ["http:", "", "www.w3.org", "ns", "ttml#styling"].join("/");
    let time_base = "smpte";
    let drop_mode = if report.frame_rate.drop_frame {
        "dropNTSC"
    } else {
        "nonDrop"
    };
    let nominal = report.frame_rate.nominal_fps();
    let frame_rate_mult = format!(
        "{} {}",
        report.frame_rate.numerator,
        report.frame_rate.denominator.saturating_mul(nominal.max(1))
    );

    let mut xml = String::new();
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    xml.push_str(&format!(
        "<tt xml:lang=\"{}\" xmlns=\"{ttml_ns}\" xmlns:ttp=\"{ttp_ns}\" xmlns:tts=\"{tts_ns}\" ttp:timeBase=\"{time_base}\" ttp:frameRate=\"{nominal}\" ttp:frameRateMultiplier=\"{frame_rate_mult}\" ttp:dropMode=\"{drop_mode}\" ttp:tickRate=\"{}\">\n",
        escape_xml(language),
        report.tick_rate
    ));
    xml.push_str("  <head>\n    <layout>\n");
    for region in regions {
        xml.push_str(&format!(
            "      <region xml:id=\"{}\" tts:origin=\"{}.{}% {}.{}%\" tts:extent=\"{}.{}% {}.{}%\" tts:displayAlign=\"{}\"/>\n",
            escape_xml(&region.id),
            region.origin_x_pct_x10 / 10,
            region.origin_x_pct_x10 % 10,
            region.origin_y_pct_x10 / 10,
            region.origin_y_pct_x10 % 10,
            region.extent_w_pct_x10 / 10,
            region.extent_w_pct_x10 % 10,
            region.extent_h_pct_x10 / 10,
            region.extent_h_pct_x10 % 10,
            region.display_align.as_ttml_attr()
        ));
    }
    xml.push_str("    </layout>\n  </head>\n  <body>\n    <div>\n");
    for cue in &report.cues {
        let content = cue
            .lines
            .iter()
            .map(|l| escape_xml(l))
            .collect::<Vec<_>>()
            .join("<br/>");
        let agent_attr = match &cue.speaker_tag {
            Some(tag) => format!(" ttm:agent=\"{}\"", escape_xml(tag)),
            None => String::new(),
        };
        xml.push_str(&format!(
            "      <tt:p xml:id=\"{}\" region=\"{}\" begin=\"{}\" end=\"{}\" data-lane=\"{}\"{agent_attr}>{content}</tt:p>\n",
            escape_xml(&cue.id),
            escape_xml(&cue.region_id),
            cue.begin.format_smpte(),
            cue.end.format_smpte(),
            cue.lane_index
        ));
    }
    xml.push_str("    </div>\n  </body>\n</tt>\n");
    Ok(xml)
}

pub fn summarize_by_region(report: &AlignmentReport) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for cue in &report.cues {
        *counts.entry(cue.region_id.clone()).or_insert(0) += 1;
    }
    counts
}

#[cfg(test)]
mod tests;
