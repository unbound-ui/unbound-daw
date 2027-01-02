use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimecodeRate {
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

impl TimecodeRate {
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

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps23976 | Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Ndf | Self::Fps2997Df | Self::Fps30 => 30,
            Self::Fps50 => 50,
            Self::Fps5994Ndf | Self::Fps5994Df | Self::Fps60 => 60,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Df | Self::Fps5994Df)
    }

    pub fn drop_frames_per_minute(self) -> u64 {
        match self {
            Self::Fps2997Df => 2,
            Self::Fps5994Df => 4,
            _ => 0,
        }
    }

    pub fn frames_per_24_hours(self) -> u64 {
        let nom = u64::from(self.nominal_fps());
        let total_minutes = 24_u64 * 60;
        let dropped_minutes = total_minutes - (total_minutes / 10);
        total_minutes * 60 * nom - dropped_minutes * self.drop_frames_per_minute()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 NDF",
            Self::Fps24 => "24 NDF",
            Self::Fps25 => "25 NDF",
            Self::Fps2997Ndf => "29.97 NDF",
            Self::Fps2997Df => "29.97 DF",
            Self::Fps30 => "30 NDF",
            Self::Fps50 => "50 NDF",
            Self::Fps5994Ndf => "59.94 NDF",
            Self::Fps5994Df => "59.94 DF",
            Self::Fps60 => "60 NDF",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodecError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidTimecodeFormat {
        raw: String,
    },
    TimecodeComponentOutOfRange {
        field: &'static str,
        value: u64,
        max_allowed: u64,
    },
    DropFrameFlagMismatch {
        rate_label: &'static str,
        actual_drop_frame: bool,
    },
    IllegalDropFrameNumber {
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate_label: &'static str,
    },
    FrameIndexOutOfRange {
        frame_index: u64,
        max_frames: u64,
    },
    InvalidHexColor {
        raw: String,
    },
    InvalidRegionBounds {
        region_id: u32,
        start_samples: u64,
        end_samples: u64,
    },
    CsvUnterminatedQuote {
        line: usize,
    },
    CsvStrayQuote {
        line: usize,
        column: usize,
    },
    CsvMissingRequiredHeader {
        column_name: &'static str,
    },
    CsvRowParseError {
        line: usize,
        detail: String,
    },
    CsvLengthMismatch {
        line: usize,
        computed_samples: u64,
        declared_samples: u64,
        tolerance_samples: u64,
    },
    EdlSyntaxError {
        line: usize,
        detail: String,
    },
    EdlFcmMismatch {
        declared_drop_frame: bool,
        rate_label: &'static str,
    },
    EdlEventDurationError {
        event_number: u32,
        detail: String,
    },
    ValidationFailed {
        error_count: usize,
        summary: String,
    },
    Overflow {
        context: &'static str,
    },
}

impl fmt::Display for CodecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{} 赫兹（必须大于 0）", sample_rate_hz)
            }
            Self::InvalidTimecodeFormat { raw } => {
                write!(f, "时间码格式无效：「{}」不符合 时:分:秒:帧 规范", raw)
            }
            Self::TimecodeComponentOutOfRange {
                field,
                value,
                max_allowed,
            } => write!(
                f,
                "时间码分量越界：{}={}，允许最大值为 {}",
                field, value, max_allowed
            ),
            Self::DropFrameFlagMismatch {
                rate_label,
                actual_drop_frame,
            } => {
                let flag_text = if *actual_drop_frame {
                    "丢帧"
                } else {
                    "非丢帧"
                };
                write!(
                    f,
                    "时间码丢帧标志与帧率不匹配：帧率为 {}，实际标记为{}",
                    rate_label, flag_text
                )
            }
            Self::IllegalDropFrameNumber {
                hours,
                minutes,
                seconds,
                frames,
                rate_label,
            } => write!(
                f,
                "非法丢帧编号：{:02}:{:02}:{:02};{:02} 在 {} 规范下属于被跳过帧",
                hours, minutes, seconds, frames, rate_label
            ),
            Self::FrameIndexOutOfRange {
                frame_index,
                max_frames,
            } => write!(
                f,
                "帧序号超出 24 小时范围：{}（上限 {}）",
                frame_index, max_frames
            ),
            Self::InvalidHexColor { raw } => {
                write!(f, "十六进制颜色格式无效：「{}」", raw)
            }
            Self::InvalidRegionBounds {
                region_id,
                start_samples,
                end_samples,
            } => write!(
                f,
                "区间 {} 起止位置非法：起始采样 {} 不小于结束采样 {}",
                region_id, start_samples, end_samples
            ),
            Self::CsvUnterminatedQuote { line } => {
                write!(f, "第 {} 行存在未闭合的双引号字段", line)
            }
            Self::CsvStrayQuote { line, column } => {
                write!(f, "第 {} 行第 {} 列出现非法双引号字符", line, column)
            }
            Self::CsvMissingRequiredHeader { column_name } => {
                write!(f, "缺少必需的表头列：「{}」", column_name)
            }
            Self::CsvRowParseError { line, detail } => {
                write!(f, "第 {} 行解析失败：{}", line, detail)
            }
            Self::CsvLengthMismatch {
                line,
                computed_samples,
                declared_samples,
                tolerance_samples,
            } => write!(
                f,
                "第 {} 行区间长度与起止差值不一致：计算值 {} 采样，声明值 {} 采样，允许容差 {} 采样",
                line, computed_samples, declared_samples, tolerance_samples
            ),
            Self::EdlSyntaxError { line, detail } => {
                write!(f, "第 {} 行剪辑决策表语法错误：{}", line, detail)
            }
            Self::EdlFcmMismatch {
                declared_drop_frame,
                rate_label,
            } => {
                let mode_text = if *declared_drop_frame {
                    "丢帧模式"
                } else {
                    "非丢帧模式"
                };
                write!(
                    f,
                    "帧计数模式与目标帧率冲突：声明为{}，目标帧率为 {}",
                    mode_text, rate_label
                )
            }
            Self::EdlEventDurationError {
                event_number,
                detail,
            } => write!(f, "事件 {:03} 时长校验失败：{}", event_number, detail),
            Self::ValidationFailed {
                error_count,
                summary,
            } => write!(f, "校验未通过（共 {} 项错误）：{}", error_count, summary),
            Self::Overflow { context } => {
                write!(f, "数值计算发生溢出：{}", context)
            }
        }
    }
}

impl std::error::Error for CodecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: TimecodeRate,
    ) -> Result<Self, CodecError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: rate.is_drop_frame(),
        };
        tc.validate_for_rate(rate)?;
        Ok(tc)
    }

    pub fn validate_for_rate(self, rate: TimecodeRate) -> Result<(), CodecError> {
        if self.hours > 23 {
            return Err(CodecError::TimecodeComponentOutOfRange {
                field: "小时",
                value: u64::from(self.hours),
                max_allowed: 23,
            });
        }
        if self.minutes > 59 {
            return Err(CodecError::TimecodeComponentOutOfRange {
                field: "分钟",
                value: u64::from(self.minutes),
                max_allowed: 59,
            });
        }
        if self.seconds > 59 {
            return Err(CodecError::TimecodeComponentOutOfRange {
                field: "秒",
                value: u64::from(self.seconds),
                max_allowed: 59,
            });
        }
        let nom = rate.nominal_fps();
        if self.frames >= nom {
            return Err(CodecError::TimecodeComponentOutOfRange {
                field: "帧",
                value: u64::from(self.frames),
                max_allowed: u64::from(nom.saturating_sub(1)),
            });
        }
        if self.drop_frame != rate.is_drop_frame() {
            return Err(CodecError::DropFrameFlagMismatch {
                rate_label: rate.label(),
                actual_drop_frame: self.drop_frame,
            });
        }
        let drop = rate.drop_frames_per_minute();
        if drop > 0 && self.seconds == 0 && self.minutes % 10 != 0 && u64::from(self.frames) < drop
        {
            return Err(CodecError::IllegalDropFrameNumber {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
                rate_label: rate.label(),
            });
        }
        Ok(())
    }

    pub fn parse(
        raw: &str,
        rate: TimecodeRate,
        strict_separator: bool,
    ) -> Result<Self, CodecError> {
        let trimmed = raw.trim();
        let bytes = trimmed.as_bytes();
        if bytes.len() != 11 {
            return Err(CodecError::InvalidTimecodeFormat {
                raw: trimmed.to_string(),
            });
        }
        if bytes[2] != b':' || bytes[5] != b':' {
            return Err(CodecError::InvalidTimecodeFormat {
                raw: trimmed.to_string(),
            });
        }
        let sep = bytes[8];
        let parsed_drop = match sep {
            b':' => false,
            b';' | b'.' => true,
            _ => {
                return Err(CodecError::InvalidTimecodeFormat {
                    raw: trimmed.to_string(),
                });
            }
        };
        if strict_separator && sep == b'.' {
            return Err(CodecError::InvalidTimecodeFormat {
                raw: trimmed.to_string(),
            });
        }
        let hours = parse_two_digits(&bytes[0..2], trimmed)?;
        let minutes = parse_two_digits(&bytes[3..5], trimmed)?;
        let seconds = parse_two_digits(&bytes[6..8], trimmed)?;
        let frames = parse_two_digits(&bytes[9..11], trimmed)?;

        let drop_frame = if strict_separator {
            parsed_drop
        } else {
            rate.is_drop_frame()
        };
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame,
        };
        tc.validate_for_rate(rate)?;
        Ok(tc)
    }

    pub fn format_canonical(self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }

    pub fn to_frame_index(self, rate: TimecodeRate) -> Result<u64, CodecError> {
        self.validate_for_rate(rate)?;
        let nom = u64::from(rate.nominal_fps());
        let total_minutes = u64::from(self.hours) * 60 + u64::from(self.minutes);
        let base_frames =
            (total_minutes * 60 + u64::from(self.seconds)) * nom + u64::from(self.frames);
        let drop = rate.drop_frames_per_minute();
        if drop == 0 {
            return Ok(base_frames);
        }
        let dropped = drop * (total_minutes - total_minutes / 10);
        base_frames
            .checked_sub(dropped)
            .ok_or(CodecError::Overflow {
                context: "丢帧序号计算下溢",
            })
    }

    pub fn from_frame_index(frame_index: u64, rate: TimecodeRate) -> Result<Self, CodecError> {
        let max_frames = rate.frames_per_24_hours();
        if frame_index >= max_frames {
            return Err(CodecError::FrameIndexOutOfRange {
                frame_index,
                max_frames,
            });
        }
        let nom = u64::from(rate.nominal_fps());
        let drop = rate.drop_frames_per_minute();
        let adjusted = if drop == 0 {
            frame_index
        } else {
            let frames_per_10_min = nom * 600 - drop * 9;
            let frames_per_min = nom * 60 - drop;
            let ten_min_blocks = frame_index / frames_per_10_min;
            let remainder = frame_index % frames_per_10_min;
            let extra_drop = if remainder < drop {
                0
            } else {
                let extra_minutes = (remainder - drop) / frames_per_min;
                drop * extra_minutes
            };
            frame_index + drop * 9 * ten_min_blocks + extra_drop
        };

        let frames = (adjusted % nom) as u8;
        let total_seconds = adjusted / nom;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours = (total_minutes / 60) as u8;

        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: rate.is_drop_frame(),
        };
        tc.validate_for_rate(rate)?;
        Ok(tc)
    }

    pub fn to_samples(self, rate: TimecodeRate, sample_rate_hz: u32) -> Result<u64, CodecError> {
        if sample_rate_hz == 0 {
            return Err(CodecError::InvalidSampleRate { sample_rate_hz });
        }
        let frame_index = self.to_frame_index(rate)?;
        frame_index_to_samples(frame_index, rate, sample_rate_hz)
    }

    pub fn from_samples(
        samples: u64,
        rate: TimecodeRate,
        sample_rate_hz: u32,
    ) -> Result<Self, CodecError> {
        if sample_rate_hz == 0 {
            return Err(CodecError::InvalidSampleRate { sample_rate_hz });
        }
        let frame_index = samples_to_frame_index(samples, rate, sample_rate_hz)?;
        Self::from_frame_index(frame_index, rate)
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.format_canonical())
    }
}

fn parse_two_digits(slice: &[u8], full: &str) -> Result<u8, CodecError> {
    if slice.len() != 2 || !slice[0].is_ascii_digit() || !slice[1].is_ascii_digit() {
        return Err(CodecError::InvalidTimecodeFormat {
            raw: full.to_string(),
        });
    }
    Ok((slice[0] - b'0') * 10 + (slice[1] - b'0'))
}

pub fn frame_index_to_samples(
    frame_index: u64,
    rate: TimecodeRate,
    sample_rate_hz: u32,
) -> Result<u64, CodecError> {
    if sample_rate_hz == 0 {
        return Err(CodecError::InvalidSampleRate { sample_rate_hz });
    }
    let (num, den) = rate.rational_fps();
    let numerator = u128::from(frame_index)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_mul(u128::from(den)))
        .and_then(|v| v.checked_add(u128::from(num) / 2))
        .ok_or(CodecError::Overflow {
            context: "帧序号转采样点溢出",
        })?;
    let samples = numerator / u128::from(num);
    u64::try_from(samples).map_err(|_| CodecError::Overflow {
        context: "采样点超出无符号 64 位整数范围",
    })
}

pub fn samples_to_frame_index(
    samples: u64,
    rate: TimecodeRate,
    sample_rate_hz: u32,
) -> Result<u64, CodecError> {
    if sample_rate_hz == 0 {
        return Err(CodecError::InvalidSampleRate { sample_rate_hz });
    }
    let (num, den) = rate.rational_fps();
    let denom = u128::from(sample_rate_hz)
        .checked_mul(u128::from(den))
        .ok_or(CodecError::Overflow {
            context: "采样率分母计算溢出",
        })?;
    let numerator = u128::from(samples)
        .checked_mul(u128::from(num))
        .and_then(|v| v.checked_add(denom / 2))
        .ok_or(CodecError::Overflow {
            context: "采样点转帧序号溢出",
        })?;
    let frames = numerator / denom;
    u64::try_from(frames).map_err(|_| CodecError::Overflow {
        context: "帧序号超出无符号 64 位整数范围",
    })
}

pub fn seconds_micros_to_samples(micros: u64, sample_rate_hz: u32) -> Result<u64, CodecError> {
    if sample_rate_hz == 0 {
        return Err(CodecError::InvalidSampleRate { sample_rate_hz });
    }
    let numerator = u128::from(micros)
        .checked_mul(u128::from(sample_rate_hz))
        .and_then(|v| v.checked_add(500_000))
        .ok_or(CodecError::Overflow {
            context: "微秒转采样点溢出",
        })?;
    let samples = numerator / 1_000_000;
    u64::try_from(samples).map_err(|_| CodecError::Overflow {
        context: "采样点超出无符号 64 位整数范围",
    })
}

pub fn samples_to_seconds_micros(samples: u64, sample_rate_hz: u32) -> Result<u64, CodecError> {
    if sample_rate_hz == 0 {
        return Err(CodecError::InvalidSampleRate { sample_rate_hz });
    }
    let numerator = u128::from(samples)
        .checked_mul(1_000_000)
        .and_then(|v| v.checked_add(u128::from(sample_rate_hz) / 2))
        .ok_or(CodecError::Overflow {
            context: "采样点转微秒溢出",
        })?;
    let micros = numerator / u128::from(sample_rate_hz);
    u64::try_from(micros).map_err(|_| CodecError::Overflow {
        context: "微秒值超出无符号 64 位整数范围",
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimelineTimebase {
    pub sample_rate_hz: u32,
    pub frame_rate: TimecodeRate,
    pub start_offset_frames: u64,
}

impl TimelineTimebase {
    pub fn new(
        sample_rate_hz: u32,
        frame_rate: TimecodeRate,
        start_offset_frames: u64,
    ) -> Result<Self, CodecError> {
        if sample_rate_hz == 0 {
            return Err(CodecError::InvalidSampleRate { sample_rate_hz });
        }
        let max_frames = frame_rate.frames_per_24_hours();
        if start_offset_frames >= max_frames {
            return Err(CodecError::FrameIndexOutOfRange {
                frame_index: start_offset_frames,
                max_frames,
            });
        }
        Ok(Self {
            sample_rate_hz,
            frame_rate,
            start_offset_frames,
        })
    }

    pub fn samples_to_timecode(self, samples: u64) -> Result<SmpteTimecode, CodecError> {
        let rel_frames = samples_to_frame_index(samples, self.frame_rate, self.sample_rate_hz)?;
        let abs_frames =
            rel_frames
                .checked_add(self.start_offset_frames)
                .ok_or(CodecError::Overflow {
                    context: "时间码起始偏移相加溢出",
                })?;
        SmpteTimecode::from_frame_index(abs_frames, self.frame_rate)
    }

    pub fn timecode_to_samples(self, tc: SmpteTimecode) -> Result<u64, CodecError> {
        let abs_frames = tc.to_frame_index(self.frame_rate)?;
        let rel_frames =
            abs_frames
                .checked_sub(self.start_offset_frames)
                .ok_or(CodecError::Overflow {
                    context: "时间码早于工程起始偏移",
                })?;
        frame_index_to_samples(rel_frames, self.frame_rate, self.sample_rate_hz)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RgbaColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl RgbaColor {
    pub fn from_rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    pub fn parse_hex(raw: &str) -> Result<Self, CodecError> {
        let trimmed = raw.trim();
        let hex = match trimmed.strip_prefix('#') {
            Some(v) => v,
            None => trimmed,
        };
        if hex.len() != 6 && hex.len() != 8 {
            return Err(CodecError::InvalidHexColor {
                raw: trimmed.to_string(),
            });
        }
        let r = parse_hex_byte(&hex[0..2], trimmed)?;
        let g = parse_hex_byte(&hex[2..4], trimmed)?;
        let b = parse_hex_byte(&hex[4..6], trimmed)?;
        let a = if hex.len() == 8 {
            parse_hex_byte(&hex[6..8], trimmed)?
        } else {
            255
        };
        Ok(Self { r, g, b, a })
    }

    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
        }
    }

    pub fn from_edl_color_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_uppercase().as_str() {
            "RED" => Some(Self::from_rgb(220, 50, 47)),
            "GREEN" => Some(Self::from_rgb(133, 153, 0)),
            "BLUE" => Some(Self::from_rgb(38, 139, 210)),
            "YELLOW" => Some(Self::from_rgb(181, 137, 0)),
            "CYAN" => Some(Self::from_rgb(42, 161, 152)),
            "MAGENTA" => Some(Self::from_rgb(211, 54, 130)),
            "WHITE" => Some(Self::from_rgb(255, 255, 255)),
            "BLACK" => Some(Self::from_rgb(0, 0, 0)),
            _ => None,
        }
    }

    pub fn to_edl_color_name(self) -> &'static str {
        let palette: [(&'static str, (u8, u8, u8)); 8] = [
            ("RED", (220, 50, 47)),
            ("GREEN", (133, 153, 0)),
            ("BLUE", (38, 139, 210)),
            ("YELLOW", (181, 137, 0)),
            ("CYAN", (42, 161, 152)),
            ("MAGENTA", (211, 54, 130)),
            ("WHITE", (255, 255, 255)),
            ("BLACK", (0, 0, 0)),
        ];
        let mut best_name = "BLUE";
        let mut best_dist = u32::MAX;
        for (name, (pr, pg, pb)) in palette {
            let dr = i32::from(self.r) - i32::from(pr);
            let dg = i32::from(self.g) - i32::from(pg);
            let db = i32::from(self.b) - i32::from(pb);
            let dist = (dr * dr + dg * dg + db * db) as u32;
            if dist < best_dist {
                best_dist = dist;
                best_name = name;
            }
        }
        best_name
    }
}

fn parse_hex_byte(pair: &str, raw: &str) -> Result<u8, CodecError> {
    u8::from_str_radix(pair, 16).map_err(|_| CodecError::InvalidHexColor {
        raw: raw.to_string(),
    })
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerKind {
    Cue,
    Chapter,
    Section,
    PunchIn,
    PunchOut,
    SyncPoint,
    Comment,
    Custom(String),
}

impl MarkerKind {
    pub fn as_code(&self) -> &str {
        match self {
            Self::Cue => "CUE",
            Self::Chapter => "CHAPTER",
            Self::Section => "SECTION",
            Self::PunchIn => "PUNCH_IN",
            Self::PunchOut => "PUNCH_OUT",
            Self::SyncPoint => "SYNC_POINT",
            Self::Comment => "COMMENT",
            Self::Custom(tag) => tag.as_str(),
        }
    }

    pub fn parse(raw: &str) -> Self {
        let trimmed = raw.trim();
        match trimmed.to_ascii_uppercase().as_str() {
            "" | "CUE" | "MARKER" | "M" => Self::Cue,
            "CHAPTER" => Self::Chapter,
            "SECTION" => Self::Section,
            "PUNCH_IN" | "PUNCHIN" => Self::PunchIn,
            "PUNCH_OUT" | "PUNCHOUT" => Self::PunchOut,
            "SYNC_POINT" | "SYNCPOINT" | "SYNC" => Self::SyncPoint,
            "COMMENT" | "NOTE" => Self::Comment,
            _ => Self::Custom(trimmed.to_string()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectMarker {
    pub id: u32,
    pub name: String,
    pub position_samples: u64,
    pub kind: MarkerKind,
    pub color: Option<RgbaColor>,
    pub comment: String,
    pub track_name: Option<String>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProjectRegion {
    pub id: u32,
    pub name: String,
    pub start_samples: u64,
    pub end_samples: u64,
    pub color: Option<RgbaColor>,
    pub comment: String,
    pub track_name: Option<String>,
    pub metadata: BTreeMap<String, String>,
}

impl ProjectRegion {
    pub fn duration_samples(&self) -> Result<u64, CodecError> {
        if self.end_samples <= self.start_samples {
            return Err(CodecError::InvalidRegionBounds {
                region_id: self.id,
                start_samples: self.start_samples,
                end_samples: self.end_samples,
            });
        }
        Ok(self.end_samples - self.start_samples)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: &'static str,
    pub line: Option<usize>,
    pub message: String,
}

impl fmt::Display for ValidationDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let level = match self.severity {
            DiagnosticSeverity::Error => "错误",
            DiagnosticSeverity::Warning => "警告",
        };
        if let Some(line) = self.line {
            write!(
                f,
                "[{}][{}][第{}行] {}",
                level, self.code, line, self.message
            )
        } else {
            write!(f, "[{}][{}] {}", level, self.code, self.message)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationPolicy {
    pub allow_region_overlap: bool,
    pub require_non_empty_name: bool,
    pub require_monotonic_order: bool,
    pub max_markers: usize,
    pub max_regions: usize,
    pub length_tolerance_samples: u64,
}

impl Default for ValidationPolicy {
    fn default() -> Self {
        Self {
            allow_region_overlap: false,
            require_non_empty_name: true,
            require_monotonic_order: false,
            max_markers: 100_000,
            max_regions: 100_000,
            length_tolerance_samples: 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ValidationReport {
    pub diagnostics: Vec<ValidationDiagnostic>,
    pub error_count: usize,
    pub warning_count: usize,
    pub checked_markers: usize,
    pub checked_regions: usize,
}

impl ValidationReport {
    pub fn is_valid(&self) -> bool {
        self.error_count == 0
    }

    pub fn push(
        &mut self,
        severity: DiagnosticSeverity,
        code: &'static str,
        line: Option<usize>,
        message: String,
    ) {
        match severity {
            DiagnosticSeverity::Error => self.error_count += 1,
            DiagnosticSeverity::Warning => self.warning_count += 1,
        }
        self.diagnostics.push(ValidationDiagnostic {
            severity,
            code,
            line,
            message,
        });
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionOverlap {
    pub first_id: u32,
    pub second_id: u32,
    pub overlap_start_samples: u64,
    pub overlap_end_samples: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictStrategy {
    KeepExisting,
    OverwriteIncoming,
    RenumberIncoming,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimelineAnnotationSet {
    pub project_title: String,
    pub timebase: TimelineTimebase,
    pub markers: Vec<ProjectMarker>,
    pub regions: Vec<ProjectRegion>,
}

impl TimelineAnnotationSet {
    pub fn new(project_title: impl Into<String>, timebase: TimelineTimebase) -> Self {
        Self {
            project_title: project_title.into(),
            timebase,
            markers: Vec::new(),
            regions: Vec::new(),
        }
    }

    pub fn normalize_sorted(&mut self) {
        self.markers.sort_by(|a, b| {
            a.position_samples
                .cmp(&b.position_samples)
                .then(a.id.cmp(&b.id))
        });
        self.regions.sort_by(|a, b| {
            a.start_samples
                .cmp(&b.start_samples)
                .then(a.end_samples.cmp(&b.end_samples))
                .then(a.id.cmp(&b.id))
        });
    }

    pub fn detect_region_overlaps(&self) -> Vec<RegionOverlap> {
        let mut ordered: Vec<&ProjectRegion> = self.regions.iter().collect();
        ordered.sort_by(|a, b| {
            a.start_samples
                .cmp(&b.start_samples)
                .then(a.end_samples.cmp(&b.end_samples))
                .then(a.id.cmp(&b.id))
        });
        let mut overlaps = Vec::new();
        for i in 0..ordered.len() {
            for j in (i + 1)..ordered.len() {
                let first = ordered[i];
                let second = ordered[j];
                if second.start_samples >= first.end_samples {
                    break;
                }
                let overlap_end = first.end_samples.min(second.end_samples);
                if overlap_end > second.start_samples {
                    overlaps.push(RegionOverlap {
                        first_id: first.id,
                        second_id: second.id,
                        overlap_start_samples: second.start_samples,
                        overlap_end_samples: overlap_end,
                    });
                }
            }
        }
        overlaps
    }

    pub fn validate(&self, policy: &ValidationPolicy) -> ValidationReport {
        let mut report = ValidationReport {
            diagnostics: Vec::new(),
            error_count: 0,
            warning_count: 0,
            checked_markers: self.markers.len(),
            checked_regions: self.regions.len(),
        };

        if self.timebase.sample_rate_hz == 0 {
            report.push(
                DiagnosticSeverity::Error,
                "TIMEBASE_SAMPLE_RATE",
                None,
                String::from("工程时基采样率不能为 0"),
            );
            return report;
        }

        if self.markers.len() > policy.max_markers {
            report.push(
                DiagnosticSeverity::Error,
                "MARKER_LIMIT_EXCEEDED",
                None,
                format!(
                    "标记数量 {} 超过策略上限 {}",
                    self.markers.len(),
                    policy.max_markers
                ),
            );
        }

        if self.regions.len() > policy.max_regions {
            report.push(
                DiagnosticSeverity::Error,
                "REGION_LIMIT_EXCEEDED",
                None,
                format!(
                    "区间数量 {} 超过策略上限 {}",
                    self.regions.len(),
                    policy.max_regions
                ),
            );
        }

        let mut seen_marker_ids = BTreeSet::new();
        let mut prev_marker_pos: Option<u64> = None;
        for marker in &self.markers {
            if !seen_marker_ids.insert(marker.id) {
                report.push(
                    DiagnosticSeverity::Error,
                    "DUPLICATE_MARKER_ID",
                    None,
                    format!("存在重复的标记编号：{}", marker.id),
                );
            }
            if policy.require_non_empty_name && marker.name.trim().is_empty() {
                report.push(
                    DiagnosticSeverity::Error,
                    "EMPTY_MARKER_NAME",
                    None,
                    format!("标记 {} 的名称不能为空", marker.id),
                );
            }
            if let Err(err) = self.timebase.samples_to_timecode(marker.position_samples) {
                report.push(
                    DiagnosticSeverity::Error,
                    "MARKER_TIMECODE_RANGE",
                    None,
                    format!("标记 {} 位置无法转换为合法时间码：{}", marker.id, err),
                );
            }
            if policy.require_monotonic_order
                && let Some(prev) = prev_marker_pos
                && marker.position_samples < prev
            {
                report.push(
                    DiagnosticSeverity::Warning,
                    "MARKER_ORDER_NON_MONOTONIC",
                    None,
                    format!(
                        "标记 {} 位置 {} 早于前一项位置 {}",
                        marker.id, marker.position_samples, prev
                    ),
                );
            }
            prev_marker_pos = Some(marker.position_samples);
        }

        let mut seen_region_ids = BTreeSet::new();
        let mut prev_region_start: Option<u64> = None;
        for region in &self.regions {
            if !seen_region_ids.insert(region.id) {
                report.push(
                    DiagnosticSeverity::Error,
                    "DUPLICATE_REGION_ID",
                    None,
                    format!("存在重复的区间编号：{}", region.id),
                );
            }
            if policy.require_non_empty_name && region.name.trim().is_empty() {
                report.push(
                    DiagnosticSeverity::Error,
                    "EMPTY_REGION_NAME",
                    None,
                    format!("区间 {} 的名称不能为空", region.id),
                );
            }
            if region.end_samples <= region.start_samples {
                report.push(
                    DiagnosticSeverity::Error,
                    "INVALID_REGION_BOUNDS",
                    None,
                    format!(
                        "区间 {} 结束位置 {} 必须大于起始位置 {}",
                        region.id, region.end_samples, region.start_samples
                    ),
                );
            }
            if let Err(err) = self.timebase.samples_to_timecode(region.start_samples) {
                report.push(
                    DiagnosticSeverity::Error,
                    "REGION_START_TIMECODE_RANGE",
                    None,
                    format!("区间 {} 起始位置超出时间码范围：{}", region.id, err),
                );
            }
            if let Err(err) = self.timebase.samples_to_timecode(region.end_samples) {
                report.push(
                    DiagnosticSeverity::Error,
                    "REGION_END_TIMECODE_RANGE",
                    None,
                    format!("区间 {} 结束位置超出时间码范围：{}", region.id, err),
                );
            }
            if policy.require_monotonic_order
                && let Some(prev) = prev_region_start
                && region.start_samples < prev
            {
                report.push(
                    DiagnosticSeverity::Warning,
                    "REGION_ORDER_NON_MONOTONIC",
                    None,
                    format!(
                        "区间 {} 起始位置 {} 早于前一项起始位置 {}",
                        region.id, region.start_samples, prev
                    ),
                );
            }
            prev_region_start = Some(region.start_samples);
        }

        let overlaps = self.detect_region_overlaps();
        if !overlaps.is_empty() {
            let severity = if policy.allow_region_overlap {
                DiagnosticSeverity::Warning
            } else {
                DiagnosticSeverity::Error
            };
            for ov in overlaps {
                report.push(
                    severity,
                    "REGION_OVERLAP",
                    None,
                    format!(
                        "区间 {} 与区间 {} 存在重叠（{}..{} 采样）",
                        ov.first_id, ov.second_id, ov.overlap_start_samples, ov.overlap_end_samples
                    ),
                );
            }
        }

        report
    }

    pub fn merge_from(&mut self, incoming: &Self, strategy: ConflictStrategy) {
        let mut marker_map: BTreeMap<u32, ProjectMarker> =
            self.markers.drain(..).map(|m| (m.id, m)).collect();
        let mut next_marker_id = match marker_map.keys().next_back().copied() {
            Some(v) => v,
            None => 0,
        } + 1;
        for marker in &incoming.markers {
            if marker_map.contains_key(&marker.id) {
                match strategy {
                    ConflictStrategy::KeepExisting => {}
                    ConflictStrategy::OverwriteIncoming => {
                        marker_map.insert(marker.id, marker.clone());
                    }
                    ConflictStrategy::RenumberIncoming => {
                        let mut cloned = marker.clone();
                        cloned.id = next_marker_id;
                        next_marker_id += 1;
                        marker_map.insert(cloned.id, cloned);
                    }
                }
            } else {
                marker_map.insert(marker.id, marker.clone());
                if marker.id >= next_marker_id {
                    next_marker_id = marker.id + 1;
                }
            }
        }
        self.markers = marker_map.into_values().collect();

        let mut region_map: BTreeMap<u32, ProjectRegion> =
            self.regions.drain(..).map(|r| (r.id, r)).collect();
        let mut next_region_id = match region_map.keys().next_back().copied() {
            Some(v) => v,
            None => 0,
        } + 1;
        for region in &incoming.regions {
            if region_map.contains_key(&region.id) {
                match strategy {
                    ConflictStrategy::KeepExisting => {}
                    ConflictStrategy::OverwriteIncoming => {
                        region_map.insert(region.id, region.clone());
                    }
                    ConflictStrategy::RenumberIncoming => {
                        let mut cloned = region.clone();
                        cloned.id = next_region_id;
                        next_region_id += 1;
                        region_map.insert(cloned.id, cloned);
                    }
                }
            } else {
                region_map.insert(region.id, region.clone());
                if region.id >= next_region_id {
                    next_region_id = region.id + 1;
                }
            }
        }
        self.regions = region_map.into_values().collect();
        self.normalize_sorted();
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CsvDialect {
    CanonicalUnbound,
    ReaperCompatible,
    ProToolsTabDelimited,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CsvTimeFormat {
    Timecode,
    Samples,
    Seconds,
    AutoDetect,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CsvCodecConfig {
    pub dialect: CsvDialect,
    pub time_format: CsvTimeFormat,
    pub emit_utf8_bom: bool,
    pub use_crlf: bool,
    pub strict_timecode_separator: bool,
    pub sanitize_formula_cells: bool,
    pub length_tolerance_samples: u64,
}

impl Default for CsvCodecConfig {
    fn default() -> Self {
        Self {
            dialect: CsvDialect::CanonicalUnbound,
            time_format: CsvTimeFormat::Timecode,
            emit_utf8_bom: false,
            use_crlf: false,
            strict_timecode_separator: true,
            sanitize_formula_cells: false,
            length_tolerance_samples: 2,
        }
    }
}

impl CsvCodecConfig {
    pub fn delimiter(&self) -> char {
        match self.dialect {
            CsvDialect::ProToolsTabDelimited => '\t',
            CsvDialect::CanonicalUnbound | CsvDialect::ReaperCompatible => ',',
        }
    }
}

pub struct CsvCodec;

impl CsvCodec {
    pub fn encode(
        set: &TimelineAnnotationSet,
        config: &CsvCodecConfig,
    ) -> Result<String, CodecError> {
        let delimiter = config.delimiter();
        let line_ending = if config.use_crlf { "\r\n" } else { "\n" };
        let mut out = String::new();
        if config.emit_utf8_bom {
            out.push('\u{FEFF}');
        }

        let headers: &[&str] = match config.dialect {
            CsvDialect::CanonicalUnbound => &[
                "#", "Name", "Kind", "Start", "End", "Length", "Color", "Track", "Comment",
            ],
            CsvDialect::ReaperCompatible => &["#", "Name", "Start", "End", "Length", "Color"],
            CsvDialect::ProToolsTabDelimited => {
                &["#", "Name", "Kind", "Start", "End", "Track", "Comment"]
            }
        };
        write_csv_row(&mut out, headers, delimiter, line_ending, false);

        for marker in &set.markers {
            let id_col = format!("M{}", marker.id);
            let start_col =
                format_csv_time(marker.position_samples, set.timebase, config.time_format)?;
            let color_col = match marker.color {
                Some(c) => c.to_hex(),
                None => String::new(),
            };
            let track_col = match &marker.track_name {
                Some(t) => t.clone(),
                None => String::new(),
            };
            let kind_col = marker.kind.as_code().to_string();

            match config.dialect {
                CsvDialect::CanonicalUnbound => {
                    let fields = [
                        id_col.as_str(),
                        marker.name.as_str(),
                        kind_col.as_str(),
                        start_col.as_str(),
                        "",
                        "",
                        color_col.as_str(),
                        track_col.as_str(),
                        marker.comment.as_str(),
                    ];
                    write_csv_row(
                        &mut out,
                        &fields,
                        delimiter,
                        line_ending,
                        config.sanitize_formula_cells,
                    );
                }
                CsvDialect::ReaperCompatible => {
                    let fields = [
                        id_col.as_str(),
                        marker.name.as_str(),
                        start_col.as_str(),
                        "",
                        "",
                        color_col.as_str(),
                    ];
                    write_csv_row(
                        &mut out,
                        &fields,
                        delimiter,
                        line_ending,
                        config.sanitize_formula_cells,
                    );
                }
                CsvDialect::ProToolsTabDelimited => {
                    let fields = [
                        id_col.as_str(),
                        marker.name.as_str(),
                        kind_col.as_str(),
                        start_col.as_str(),
                        "",
                        track_col.as_str(),
                        marker.comment.as_str(),
                    ];
                    write_csv_row(
                        &mut out,
                        &fields,
                        delimiter,
                        line_ending,
                        config.sanitize_formula_cells,
                    );
                }
            }
        }

        for region in &set.regions {
            let duration = region.duration_samples()?;
            let id_col = format!("R{}", region.id);
            let start_col =
                format_csv_time(region.start_samples, set.timebase, config.time_format)?;
            let end_col = format_csv_time(region.end_samples, set.timebase, config.time_format)?;
            let len_col = format_csv_duration(duration, set.timebase, config.time_format)?;
            let color_col = match region.color {
                Some(c) => c.to_hex(),
                None => String::new(),
            };
            let track_col = match &region.track_name {
                Some(t) => t.clone(),
                None => String::new(),
            };

            match config.dialect {
                CsvDialect::CanonicalUnbound => {
                    let fields = [
                        id_col.as_str(),
                        region.name.as_str(),
                        "REGION",
                        start_col.as_str(),
                        end_col.as_str(),
                        len_col.as_str(),
                        color_col.as_str(),
                        track_col.as_str(),
                        region.comment.as_str(),
                    ];
                    write_csv_row(
                        &mut out,
                        &fields,
                        delimiter,
                        line_ending,
                        config.sanitize_formula_cells,
                    );
                }
                CsvDialect::ReaperCompatible => {
                    let fields = [
                        id_col.as_str(),
                        region.name.as_str(),
                        start_col.as_str(),
                        end_col.as_str(),
                        len_col.as_str(),
                        color_col.as_str(),
                    ];
                    write_csv_row(
                        &mut out,
                        &fields,
                        delimiter,
                        line_ending,
                        config.sanitize_formula_cells,
                    );
                }
                CsvDialect::ProToolsTabDelimited => {
                    let fields = [
                        id_col.as_str(),
                        region.name.as_str(),
                        "REGION",
                        start_col.as_str(),
                        end_col.as_str(),
                        track_col.as_str(),
                        region.comment.as_str(),
                    ];
                    write_csv_row(
                        &mut out,
                        &fields,
                        delimiter,
                        line_ending,
                        config.sanitize_formula_cells,
                    );
                }
            }
        }

        Ok(out)
    }

    pub fn decode(
        input: &str,
        project_title: impl Into<String>,
        timebase: TimelineTimebase,
        config: &CsvCodecConfig,
    ) -> Result<TimelineAnnotationSet, CodecError> {
        let stripped = match input.strip_prefix('\u{FEFF}') {
            Some(v) => v,
            None => input,
        };
        let delimiter = config.delimiter();
        let rows = parse_rfc4180_rows(stripped, delimiter)?;
        let Some((header_line, header_cells)) = rows.first() else {
            return Err(CodecError::CsvMissingRequiredHeader {
                column_name: "Start",
            });
        };

        let mut col_map: BTreeMap<String, usize> = BTreeMap::new();
        for (idx, cell) in header_cells.iter().enumerate() {
            let norm = normalize_header_name(cell);
            if !norm.is_empty() {
                col_map.insert(norm, idx);
            }
        }

        let start_idx =
            col_map
                .get("start")
                .copied()
                .ok_or(CodecError::CsvMissingRequiredHeader {
                    column_name: "Start",
                })?;
        let name_idx =
            col_map
                .get("name")
                .copied()
                .ok_or(CodecError::CsvMissingRequiredHeader {
                    column_name: "Name",
                })?;
        let id_idx = col_map.get("id").copied();
        let kind_idx = col_map.get("kind").copied();
        let end_idx = col_map.get("end").copied();
        let length_idx = col_map.get("length").copied();
        let color_idx = col_map.get("color").copied();
        let track_idx = col_map.get("track").copied();
        let comment_idx = col_map.get("comment").copied();

        let _ = header_line;
        let mut set = TimelineAnnotationSet::new(project_title, timebase);
        let mut auto_marker_id: u32 = 1;
        let mut auto_region_id: u32 = 1;

        for (line_no, cells) in rows.iter().skip(1) {
            if cells.iter().all(|c| c.trim().is_empty()) {
                continue;
            }
            let get_cell = |opt: Option<usize>| -> &str {
                match opt.and_then(|i| cells.get(i)) {
                    Some(v) => v.as_str(),
                    None => "",
                }
            };

            let raw_id = get_cell(id_idx).trim();
            let raw_name = unsanitize_formula_cell(get_cell(Some(name_idx)));
            let raw_kind = get_cell(kind_idx).trim();
            let raw_start = get_cell(Some(start_idx)).trim();
            let raw_end = get_cell(end_idx).trim();
            let raw_length = get_cell(length_idx).trim();
            let raw_color = get_cell(color_idx).trim();
            let raw_track = unsanitize_formula_cell(get_cell(track_idx))
                .trim()
                .to_string();
            let raw_comment = unsanitize_formula_cell(get_cell(comment_idx));

            let start_samples = parse_csv_time(
                raw_start,
                timebase,
                config.time_format,
                config.strict_timecode_separator,
            )
            .map_err(|e| CodecError::CsvRowParseError {
                line: *line_no,
                detail: format!("起始时间解析失败：{}", e),
            })?;

            let color = if raw_color.is_empty() {
                None
            } else {
                Some(
                    RgbaColor::parse_hex(raw_color).map_err(|e| CodecError::CsvRowParseError {
                        line: *line_no,
                        detail: format!("颜色解析失败：{}", e),
                    })?,
                )
            };

            let track_name = if raw_track.is_empty() {
                None
            } else {
                Some(raw_track)
            };

            let (id_prefix_is_region, parsed_id) = parse_row_id(raw_id, *line_no)?;
            let kind_is_region = raw_kind.eq_ignore_ascii_case("REGION");
            let is_region = id_prefix_is_region
                || kind_is_region
                || !raw_end.is_empty()
                || !raw_length.is_empty();

            if is_region {
                let id = match parsed_id {
                    Some(v) => {
                        if v >= auto_region_id {
                            auto_region_id = v + 1;
                        }
                        v
                    }
                    None => {
                        let v = auto_region_id;
                        auto_region_id += 1;
                        v
                    }
                };

                let end_samples = if !raw_end.is_empty() {
                    parse_csv_time(
                        raw_end,
                        timebase,
                        config.time_format,
                        config.strict_timecode_separator,
                    )
                    .map_err(|e| CodecError::CsvRowParseError {
                        line: *line_no,
                        detail: format!("结束时间解析失败：{}", e),
                    })?
                } else {
                    let dur = parse_csv_duration(
                        raw_length,
                        timebase,
                        config.time_format,
                        config.strict_timecode_separator,
                    )
                    .map_err(|e| CodecError::CsvRowParseError {
                        line: *line_no,
                        detail: format!("长度字段解析失败：{}", e),
                    })?;
                    start_samples.checked_add(dur).ok_or(CodecError::Overflow {
                        context: "区间起始位置与长度相加溢出",
                    })?
                };

                if end_samples <= start_samples {
                    return Err(CodecError::InvalidRegionBounds {
                        region_id: id,
                        start_samples,
                        end_samples,
                    });
                }

                if !raw_end.is_empty() && !raw_length.is_empty() {
                    let declared_dur = parse_csv_duration(
                        raw_length,
                        timebase,
                        config.time_format,
                        config.strict_timecode_separator,
                    )
                    .map_err(|e| CodecError::CsvRowParseError {
                        line: *line_no,
                        detail: format!("长度字段解析失败：{}", e),
                    })?;
                    let computed_dur = end_samples - start_samples;
                    let diff = computed_dur.abs_diff(declared_dur);
                    if diff > config.length_tolerance_samples {
                        return Err(CodecError::CsvLengthMismatch {
                            line: *line_no,
                            computed_samples: computed_dur,
                            declared_samples: declared_dur,
                            tolerance_samples: config.length_tolerance_samples,
                        });
                    }
                }

                set.regions.push(ProjectRegion {
                    id,
                    name: raw_name,
                    start_samples,
                    end_samples,
                    color,
                    comment: raw_comment,
                    track_name,
                    metadata: BTreeMap::new(),
                });
            } else {
                let id = match parsed_id {
                    Some(v) => {
                        if v >= auto_marker_id {
                            auto_marker_id = v + 1;
                        }
                        v
                    }
                    None => {
                        let v = auto_marker_id;
                        auto_marker_id += 1;
                        v
                    }
                };
                set.markers.push(ProjectMarker {
                    id,
                    name: raw_name,
                    position_samples: start_samples,
                    kind: MarkerKind::parse(raw_kind),
                    color,
                    comment: raw_comment,
                    track_name,
                    metadata: BTreeMap::new(),
                });
            }
        }

        Ok(set)
    }
}

fn write_csv_row(
    out: &mut String,
    fields: &[&str],
    delimiter: char,
    line_ending: &str,
    sanitize_formula: bool,
) {
    for (idx, field) in fields.iter().enumerate() {
        if idx > 0 {
            out.push(delimiter);
        }
        let prepared = if sanitize_formula && should_sanitize_formula(field) {
            format!("'{}", field)
        } else {
            (*field).to_string()
        };
        let needs_quote = prepared.contains(delimiter)
            || prepared.contains('"')
            || prepared.contains('\n')
            || prepared.contains('\r');
        if needs_quote {
            out.push('"');
            for ch in prepared.chars() {
                if ch == '"' {
                    out.push('"');
                    out.push('"');
                } else {
                    out.push(ch);
                }
            }
            out.push('"');
        } else {
            out.push_str(&prepared);
        }
    }
    out.push_str(line_ending);
}

fn should_sanitize_formula(value: &str) -> bool {
    matches!(
        value.as_bytes().first().copied(),
        Some(b'=' | b'+' | b'-' | b'@')
    )
}

fn unsanitize_formula_cell(value: &str) -> String {
    if let Some(rest) = value.strip_prefix('\'')
        && should_sanitize_formula(rest)
    {
        return rest.to_string();
    }
    value.to_string()
}

fn parse_rfc4180_rows(
    input: &str,
    delimiter: char,
) -> Result<Vec<(usize, Vec<String>)>, CodecError> {
    let mut rows: Vec<(usize, Vec<String>)> = Vec::new();
    let mut current_row: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut field_just_closed_quote = false;
    let mut line_no: usize = 1;
    let mut row_start_line: usize = 1;
    let mut col_no: usize = 1;
    let mut chars = input.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    let _ = chars.next();
                    current_field.push('"');
                } else {
                    in_quotes = false;
                    field_just_closed_quote = true;
                }
            } else {
                if ch == '\n' {
                    line_no += 1;
                }
                current_field.push(ch);
            }
        } else if ch == '"' {
            if current_field.is_empty() && !field_just_closed_quote {
                in_quotes = true;
            } else {
                return Err(CodecError::CsvStrayQuote {
                    line: line_no,
                    column: col_no,
                });
            }
        } else if ch == delimiter {
            current_row.push(std::mem::take(&mut current_field));
            field_just_closed_quote = false;
            col_no += 1;
        } else if ch == '\r' {
            if chars.peek() == Some(&'\n') {
                let _ = chars.next();
            }
            current_row.push(std::mem::take(&mut current_field));
            rows.push((row_start_line, std::mem::take(&mut current_row)));
            field_just_closed_quote = false;
            line_no += 1;
            row_start_line = line_no;
            col_no = 1;
        } else if ch == '\n' {
            current_row.push(std::mem::take(&mut current_field));
            rows.push((row_start_line, std::mem::take(&mut current_row)));
            field_just_closed_quote = false;
            line_no += 1;
            row_start_line = line_no;
            col_no = 1;
        } else {
            if field_just_closed_quote {
                return Err(CodecError::CsvStrayQuote {
                    line: line_no,
                    column: col_no,
                });
            }
            current_field.push(ch);
        }
    }

    if in_quotes {
        return Err(CodecError::CsvUnterminatedQuote {
            line: row_start_line,
        });
    }
    if !current_field.is_empty() || !current_row.is_empty() {
        current_row.push(current_field);
        rows.push((row_start_line, current_row));
    }

    Ok(rows)
}

fn normalize_header_name(raw: &str) -> String {
    let trimmed = raw.trim();
    match trimmed.to_ascii_lowercase().as_str() {
        "#" | "id" | "index" | "编号" => String::from("id"),
        "name" | "title" | "label" | "名称" => String::from("name"),
        "kind" | "type" | "类型" => String::from("kind"),
        "start" | "position" | "in" | "开始" | "起始" => String::from("start"),
        "end" | "out" | "结束" => String::from("end"),
        "length" | "duration" | "长度" | "时长" => String::from("length"),
        "color" | "colour" | "颜色" => String::from("color"),
        "track" | "channel" | "轨道" => String::from("track"),
        "comment" | "comments" | "notes" | "note" | "备注" => String::from("comment"),
        other => other.to_string(),
    }
}

fn parse_row_id(raw: &str, line_no: usize) -> Result<(bool, Option<u32>), CodecError> {
    if raw.is_empty() {
        return Ok((false, None));
    }
    let upper = raw.to_ascii_uppercase();
    if let Some(rest) = upper.strip_prefix('R') {
        let id = rest
            .parse::<u32>()
            .map_err(|_| CodecError::CsvRowParseError {
                line: line_no,
                detail: format!("区间编号无效：「{}」", raw),
            })?;
        return Ok((true, Some(id)));
    }
    if let Some(rest) = upper.strip_prefix('M') {
        let id = rest
            .parse::<u32>()
            .map_err(|_| CodecError::CsvRowParseError {
                line: line_no,
                detail: format!("标记编号无效：「{}」", raw),
            })?;
        return Ok((false, Some(id)));
    }
    let id = raw
        .parse::<u32>()
        .map_err(|_| CodecError::CsvRowParseError {
            line: line_no,
            detail: format!("行编号无效：「{}」", raw),
        })?;
    Ok((false, Some(id)))
}

fn format_csv_time(
    samples: u64,
    timebase: TimelineTimebase,
    format: CsvTimeFormat,
) -> Result<String, CodecError> {
    match format {
        CsvTimeFormat::Timecode | CsvTimeFormat::AutoDetect => {
            Ok(timebase.samples_to_timecode(samples)?.format_canonical())
        }
        CsvTimeFormat::Samples => Ok(samples.to_string()),
        CsvTimeFormat::Seconds => {
            let micros = samples_to_seconds_micros(samples, timebase.sample_rate_hz)?;
            Ok(format_micros_seconds(micros))
        }
    }
}

fn format_csv_duration(
    duration_samples: u64,
    timebase: TimelineTimebase,
    format: CsvTimeFormat,
) -> Result<String, CodecError> {
    match format {
        CsvTimeFormat::Timecode | CsvTimeFormat::AutoDetect => {
            let frames = samples_to_frame_index(
                duration_samples,
                timebase.frame_rate,
                timebase.sample_rate_hz,
            )?;
            Ok(SmpteTimecode::from_frame_index(frames, timebase.frame_rate)?.format_canonical())
        }
        CsvTimeFormat::Samples => Ok(duration_samples.to_string()),
        CsvTimeFormat::Seconds => {
            let micros = samples_to_seconds_micros(duration_samples, timebase.sample_rate_hz)?;
            Ok(format_micros_seconds(micros))
        }
    }
}

fn format_micros_seconds(micros: u64) -> String {
    let whole = micros / 1_000_000;
    let frac = micros % 1_000_000;
    format!("{}.{:06}", whole, frac)
}

fn parse_csv_time(
    raw: &str,
    timebase: TimelineTimebase,
    format: CsvTimeFormat,
    strict_separator: bool,
) -> Result<u64, CodecError> {
    match format {
        CsvTimeFormat::Timecode => {
            let tc = SmpteTimecode::parse(raw, timebase.frame_rate, strict_separator)?;
            timebase.timecode_to_samples(tc)
        }
        CsvTimeFormat::Samples => {
            raw.parse::<u64>()
                .map_err(|_| CodecError::InvalidTimecodeFormat {
                    raw: raw.to_string(),
                })
        }
        CsvTimeFormat::Seconds => {
            let micros = parse_seconds_micros(raw)?;
            seconds_micros_to_samples(micros, timebase.sample_rate_hz)
        }
        CsvTimeFormat::AutoDetect => {
            if raw.contains(':') || raw.contains(';') {
                let tc = SmpteTimecode::parse(raw, timebase.frame_rate, strict_separator)?;
                timebase.timecode_to_samples(tc)
            } else if raw.contains('.') {
                let micros = parse_seconds_micros(raw)?;
                seconds_micros_to_samples(micros, timebase.sample_rate_hz)
            } else {
                raw.parse::<u64>()
                    .map_err(|_| CodecError::InvalidTimecodeFormat {
                        raw: raw.to_string(),
                    })
            }
        }
    }
}

fn parse_csv_duration(
    raw: &str,
    timebase: TimelineTimebase,
    format: CsvTimeFormat,
    strict_separator: bool,
) -> Result<u64, CodecError> {
    match format {
        CsvTimeFormat::Timecode => {
            let tc = SmpteTimecode::parse(raw, timebase.frame_rate, strict_separator)?;
            tc.to_samples(timebase.frame_rate, timebase.sample_rate_hz)
        }
        CsvTimeFormat::Samples => {
            raw.parse::<u64>()
                .map_err(|_| CodecError::InvalidTimecodeFormat {
                    raw: raw.to_string(),
                })
        }
        CsvTimeFormat::Seconds => {
            let micros = parse_seconds_micros(raw)?;
            seconds_micros_to_samples(micros, timebase.sample_rate_hz)
        }
        CsvTimeFormat::AutoDetect => {
            if raw.contains(':') || raw.contains(';') {
                let tc = SmpteTimecode::parse(raw, timebase.frame_rate, strict_separator)?;
                tc.to_samples(timebase.frame_rate, timebase.sample_rate_hz)
            } else if raw.contains('.') {
                let micros = parse_seconds_micros(raw)?;
                seconds_micros_to_samples(micros, timebase.sample_rate_hz)
            } else {
                raw.parse::<u64>()
                    .map_err(|_| CodecError::InvalidTimecodeFormat {
                        raw: raw.to_string(),
                    })
            }
        }
    }
}

fn parse_seconds_micros(raw: &str) -> Result<u64, CodecError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CodecError::InvalidTimecodeFormat {
            raw: trimmed.to_string(),
        });
    }
    let (whole_str, frac_str) = match trimmed.split_once('.') {
        Some((w, f)) => (w, f),
        None => (trimmed, ""),
    };
    let whole = whole_str
        .parse::<u64>()
        .map_err(|_| CodecError::InvalidTimecodeFormat {
            raw: trimmed.to_string(),
        })?;
    if frac_str.len() > 9 || !frac_str.bytes().all(|b| b.is_ascii_digit()) {
        return Err(CodecError::InvalidTimecodeFormat {
            raw: trimmed.to_string(),
        });
    }
    let mut frac_micros: u64 = 0;
    let mut scale: u64 = 100_000;
    for b in frac_str.bytes().take(6) {
        frac_micros += u64::from(b - b'0') * scale;
        scale /= 10;
    }
    whole
        .checked_mul(1_000_000)
        .and_then(|v| v.checked_add(frac_micros))
        .ok_or(CodecError::Overflow {
            context: "秒数转微秒溢出",
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdlChannelMode {
    Audio,
    AudioStereo,
    Video,
    AudioVideo,
    NoneChannel,
}

impl EdlChannelMode {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Audio => "A",
            Self::AudioStereo => "AA",
            Self::Video => "V",
            Self::AudioVideo => "AA/V",
            Self::NoneChannel => "NONE",
        }
    }

    pub fn parse(token: &str) -> Option<Self> {
        match token.trim().to_ascii_uppercase().as_str() {
            "A" | "A1" | "A2" | "A3" | "A4" => Some(Self::Audio),
            "AA" | "A1A2" => Some(Self::AudioStereo),
            "V" => Some(Self::Video),
            "AA/V" | "B" | "AV" => Some(Self::AudioVideo),
            "NONE" => Some(Self::NoneChannel),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EdlTransition {
    Cut,
    Dissolve { duration_frames: u16 },
    Wipe { code: u16, duration_frames: u16 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdlLocator {
    pub timecode: SmpteTimecode,
    pub color_name: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdlEvent {
    pub event_number: u32,
    pub reel_name: String,
    pub channel_mode: EdlChannelMode,
    pub transition: EdlTransition,
    pub source_in: SmpteTimecode,
    pub source_out: SmpteTimecode,
    pub record_in: SmpteTimecode,
    pub record_out: SmpteTimecode,
    pub clip_name: Option<String>,
    pub comment: Option<String>,
    pub locators: Vec<EdlLocator>,
    pub extra_notes: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdlDocument {
    pub title: String,
    pub frame_rate: TimecodeRate,
    pub events: Vec<EdlEvent>,
    pub standalone_locators: Vec<EdlLocator>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdlCodecConfig {
    pub default_reel_name: String,
    pub default_channel_mode: EdlChannelMode,
    pub strict_fcm_match: bool,
    pub strict_duration_match: bool,
    pub use_crlf: bool,
}

impl Default for EdlCodecConfig {
    fn default() -> Self {
        Self {
            default_reel_name: String::from("AX"),
            default_channel_mode: EdlChannelMode::AudioStereo,
            strict_fcm_match: true,
            strict_duration_match: true,
            use_crlf: false,
        }
    }
}

pub struct EdlCodec;

impl EdlCodec {
    pub fn encode_document(
        doc: &EdlDocument,
        config: &EdlCodecConfig,
    ) -> Result<String, CodecError> {
        let eol = if config.use_crlf { "\r\n" } else { "\n" };
        let fcm = if doc.frame_rate.is_drop_frame() {
            "DROP FRAME"
        } else {
            "NON-DROP FRAME"
        };
        let mut out = String::new();
        out.push_str(&format!("TITLE: {}{}", doc.title, eol));
        out.push_str(&format!("FCM: {}{}", fcm, eol));
        out.push_str(eol);

        for ev in &doc.events {
            validate_edl_event(ev, doc.frame_rate, config.strict_duration_match)?;
            let trans_str = match ev.transition {
                EdlTransition::Cut => String::from("C       "),
                EdlTransition::Dissolve { duration_frames } => {
                    format!("D    {:03}", duration_frames)
                }
                EdlTransition::Wipe {
                    code,
                    duration_frames,
                } => format!("W{:03} {:03}", code, duration_frames),
            };
            out.push_str(&format!(
                "{:03}  {:<8} {:<5} {} {} {} {} {}{}",
                ev.event_number,
                ev.reel_name,
                ev.channel_mode.as_token(),
                trans_str,
                ev.source_in.format_canonical(),
                ev.source_out.format_canonical(),
                ev.record_in.format_canonical(),
                ev.record_out.format_canonical(),
                eol
            ));
            if let Some(clip) = &ev.clip_name
                && !clip.trim().is_empty()
            {
                out.push_str(&format!("* FROM CLIP NAME: {}{}", clip, eol));
            }
            if let Some(comment) = &ev.comment
                && !comment.trim().is_empty()
            {
                out.push_str(&format!("* COMMENT: {}{}", comment, eol));
            }
            for (k, v) in &ev.extra_notes {
                out.push_str(&format!("* {}: {}{}", k, v, eol));
            }
            for loc in &ev.locators {
                loc.timecode.validate_for_rate(doc.frame_rate)?;
                out.push_str(&format!(
                    "* LOC: {} {} {}{}",
                    loc.timecode.format_canonical(),
                    loc.color_name,
                    loc.text,
                    eol
                ));
            }
            out.push_str(eol);
        }

        for loc in &doc.standalone_locators {
            loc.timecode.validate_for_rate(doc.frame_rate)?;
            out.push_str(&format!(
                "* LOC: {} {} {}{}",
                loc.timecode.format_canonical(),
                loc.color_name,
                loc.text,
                eol
            ));
        }

        Ok(out)
    }

    pub fn decode_document(
        input: &str,
        frame_rate: TimecodeRate,
        config: &EdlCodecConfig,
    ) -> Result<EdlDocument, CodecError> {
        let stripped = match input.strip_prefix('\u{FEFF}') {
            Some(v) => v,
            None => input,
        };
        let mut title = String::from("未命名工程");
        let mut events: Vec<EdlEvent> = Vec::new();
        let mut standalone_locators: Vec<EdlLocator> = Vec::new();

        for (idx, raw_line) in stripped.lines().enumerate() {
            let line_no = idx + 1;
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("TITLE:") {
                title = rest.trim().to_string();
                continue;
            }
            if let Some(rest) = line.strip_prefix("FCM:") {
                let mode = rest.trim().to_ascii_uppercase();
                let declared_df = match mode.as_str() {
                    "DROP FRAME" => true,
                    "NON-DROP FRAME" => false,
                    _ => {
                        return Err(CodecError::EdlSyntaxError {
                            line: line_no,
                            detail: format!("无法识别的帧计数模式：「{}」", rest.trim()),
                        });
                    }
                };
                if config.strict_fcm_match && declared_df != frame_rate.is_drop_frame() {
                    return Err(CodecError::EdlFcmMismatch {
                        declared_drop_frame: declared_df,
                        rate_label: frame_rate.label(),
                    });
                }
                continue;
            }
            if let Some(rest) = line.strip_prefix('*') {
                let body = rest.trim();
                if let Some(clip) = body.strip_prefix("FROM CLIP NAME:") {
                    if let Some(last) = events.last_mut() {
                        last.clip_name = Some(clip.trim().to_string());
                    }
                    continue;
                }
                if let Some(comment) = body.strip_prefix("COMMENT:") {
                    if let Some(last) = events.last_mut() {
                        last.comment = Some(comment.trim().to_string());
                    }
                    continue;
                }
                if let Some(loc_rest) = body.strip_prefix("LOC:") {
                    let loc = parse_edl_locator(loc_rest.trim(), frame_rate, line_no)?;
                    if let Some(last) = events.last_mut() {
                        last.locators.push(loc);
                    } else {
                        standalone_locators.push(loc);
                    }
                    continue;
                }
                if let Some((k, v)) = body.split_once(':')
                    && let Some(last) = events.last_mut()
                {
                    last.extra_notes
                        .insert(k.trim().to_string(), v.trim().to_string());
                }
                continue;
            }
            if line.starts_with("M2 ") || line.starts_with("AUD ") {
                if let Some(last) = events.last_mut() {
                    last.extra_notes
                        .insert(format!("LINE_{}", line_no), line.to_string());
                }
                continue;
            }

            let ev = parse_edl_event_line(line, frame_rate, line_no)?;
            validate_edl_event(&ev, frame_rate, config.strict_duration_match)?;
            events.push(ev);
        }

        Ok(EdlDocument {
            title,
            frame_rate,
            events,
            standalone_locators,
        })
    }

    pub fn from_annotation_set(
        set: &TimelineAnnotationSet,
        config: &EdlCodecConfig,
    ) -> Result<EdlDocument, CodecError> {
        let mut events = Vec::new();
        let mut standalone_locators = Vec::new();

        for (idx, region) in set.regions.iter().enumerate() {
            let _ = region.duration_samples()?;
            let rec_in = set.timebase.samples_to_timecode(region.start_samples)?;
            let rec_out = set.timebase.samples_to_timecode(region.end_samples)?;
            let mut extra_notes = region.metadata.clone();
            if let Some(track) = &region.track_name
                && !track.trim().is_empty()
            {
                extra_notes.insert(String::from("TRACK"), track.clone());
            }
            if let Some(color) = region.color {
                extra_notes.insert(String::from("COLOR"), color.to_hex());
            }
            events.push(EdlEvent {
                event_number: (idx + 1) as u32,
                reel_name: config.default_reel_name.clone(),
                channel_mode: config.default_channel_mode,
                transition: EdlTransition::Cut,
                source_in: rec_in,
                source_out: rec_out,
                record_in: rec_in,
                record_out: rec_out,
                clip_name: Some(region.name.clone()),
                comment: if region.comment.trim().is_empty() {
                    None
                } else {
                    Some(region.comment.clone())
                },
                locators: Vec::new(),
                extra_notes,
            });
        }

        for marker in &set.markers {
            let tc = set.timebase.samples_to_timecode(marker.position_samples)?;
            let color_name = match marker.color {
                Some(c) => c.to_edl_color_name(),
                None => "BLUE",
            }
            .to_string();
            let text = if marker.comment.trim().is_empty() {
                marker.name.clone()
            } else {
                format!("{} | {}", marker.name, marker.comment)
            };
            let loc = EdlLocator {
                timecode: tc,
                color_name,
                text,
            };
            let mut attached = false;
            for ev in &mut events {
                let rec_in_f = ev.record_in.to_frame_index(set.timebase.frame_rate)?;
                let rec_out_f = ev.record_out.to_frame_index(set.timebase.frame_rate)?;
                let loc_f = tc.to_frame_index(set.timebase.frame_rate)?;
                if loc_f >= rec_in_f && loc_f < rec_out_f {
                    ev.locators.push(loc.clone());
                    attached = true;
                    break;
                }
            }
            if !attached {
                standalone_locators.push(loc);
            }
        }

        Ok(EdlDocument {
            title: set.project_title.clone(),
            frame_rate: set.timebase.frame_rate,
            events,
            standalone_locators,
        })
    }

    pub fn to_annotation_set(
        doc: &EdlDocument,
        timebase: TimelineTimebase,
    ) -> Result<TimelineAnnotationSet, CodecError> {
        if doc.frame_rate != timebase.frame_rate {
            return Err(CodecError::EdlFcmMismatch {
                declared_drop_frame: doc.frame_rate.is_drop_frame(),
                rate_label: timebase.frame_rate.label(),
            });
        }
        let mut set = TimelineAnnotationSet::new(doc.title.clone(), timebase);
        let mut next_marker_id: u32 = 1;

        for ev in &doc.events {
            let start_samples = timebase.timecode_to_samples(ev.record_in)?;
            let end_samples = timebase.timecode_to_samples(ev.record_out)?;
            if end_samples <= start_samples {
                return Err(CodecError::InvalidRegionBounds {
                    region_id: ev.event_number,
                    start_samples,
                    end_samples,
                });
            }
            let color = ev
                .extra_notes
                .get("COLOR")
                .and_then(|c| RgbaColor::parse_hex(c).ok());
            let track_name = ev.extra_notes.get("TRACK").cloned();
            let mut metadata = ev.extra_notes.clone();
            metadata.remove("COLOR");
            metadata.remove("TRACK");
            set.regions.push(ProjectRegion {
                id: ev.event_number,
                name: match &ev.clip_name {
                    Some(n) => n.clone(),
                    None => format!("事件 {:03}", ev.event_number),
                },
                start_samples,
                end_samples,
                color,
                comment: match &ev.comment {
                    Some(c) => c.clone(),
                    None => String::new(),
                },
                track_name,
                metadata,
            });

            for loc in &ev.locators {
                let pos = timebase.timecode_to_samples(loc.timecode)?;
                let (name, comment) = split_locator_text(&loc.text);
                set.markers.push(ProjectMarker {
                    id: next_marker_id,
                    name,
                    position_samples: pos,
                    kind: MarkerKind::Cue,
                    color: RgbaColor::from_edl_color_name(&loc.color_name),
                    comment,
                    track_name: None,
                    metadata: BTreeMap::new(),
                });
                next_marker_id += 1;
            }
        }

        for loc in &doc.standalone_locators {
            let pos = timebase.timecode_to_samples(loc.timecode)?;
            let (name, comment) = split_locator_text(&loc.text);
            set.markers.push(ProjectMarker {
                id: next_marker_id,
                name,
                position_samples: pos,
                kind: MarkerKind::Cue,
                color: RgbaColor::from_edl_color_name(&loc.color_name),
                comment,
                track_name: None,
                metadata: BTreeMap::new(),
            });
            next_marker_id += 1;
        }

        set.normalize_sorted();
        Ok(set)
    }
}

fn split_locator_text(raw: &str) -> (String, String) {
    if let Some((left, right)) = raw.split_once(" | ") {
        (left.trim().to_string(), right.trim().to_string())
    } else {
        (raw.trim().to_string(), String::new())
    }
}

fn parse_edl_locator(
    body: &str,
    frame_rate: TimecodeRate,
    line_no: usize,
) -> Result<EdlLocator, CodecError> {
    let mut parts = body.split_whitespace();
    let tc_token = parts.next().ok_or_else(|| CodecError::EdlSyntaxError {
        line: line_no,
        detail: String::from("定位标记缺少时间码字段"),
    })?;
    let color_token = parts.next().ok_or_else(|| CodecError::EdlSyntaxError {
        line: line_no,
        detail: String::from("定位标记缺少颜色字段"),
    })?;
    let tc = SmpteTimecode::parse(tc_token, frame_rate, true)?;
    let remainder: Vec<&str> = parts.collect();
    let text = remainder.join(" ");
    Ok(EdlLocator {
        timecode: tc,
        color_name: color_token.to_ascii_uppercase(),
        text,
    })
}

fn parse_edl_event_line(
    line: &str,
    frame_rate: TimecodeRate,
    line_no: usize,
) -> Result<EdlEvent, CodecError> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens.len() < 8 {
        return Err(CodecError::EdlSyntaxError {
            line: line_no,
            detail: format!(
                "事件行字段数不足（当前 {} 列，至少需要 8 列）",
                tokens.len()
            ),
        });
    }
    let event_number = tokens[0]
        .parse::<u32>()
        .map_err(|_| CodecError::EdlSyntaxError {
            line: line_no,
            detail: format!("事件编号无效：「{}」", tokens[0]),
        })?;
    if event_number == 0 || event_number > 9999 {
        return Err(CodecError::EdlSyntaxError {
            line: line_no,
            detail: format!("事件编号超出 1..=9999 范围：{}", event_number),
        });
    }
    let reel_name = tokens[1].to_string();
    let channel_mode =
        EdlChannelMode::parse(tokens[2]).ok_or_else(|| CodecError::EdlSyntaxError {
            line: line_no,
            detail: format!("通道模式无效：「{}」", tokens[2]),
        })?;

    let trans_token = tokens[3].to_ascii_uppercase();
    let (transition, tc_start_idx) = if trans_token == "C" {
        (EdlTransition::Cut, 4_usize)
    } else if trans_token == "D" {
        if tokens.len() < 9 {
            return Err(CodecError::EdlSyntaxError {
                line: line_no,
                detail: String::from("叠化转场缺少时长帧数字段"),
            });
        }
        let dur = tokens[4]
            .parse::<u16>()
            .map_err(|_| CodecError::EdlSyntaxError {
                line: line_no,
                detail: format!("叠化转场帧数无效：「{}」", tokens[4]),
            })?;
        (
            EdlTransition::Dissolve {
                duration_frames: dur,
            },
            5_usize,
        )
    } else if let Some(code_str) = trans_token.strip_prefix('W') {
        if tokens.len() < 9 {
            return Err(CodecError::EdlSyntaxError {
                line: line_no,
                detail: String::from("划像转场缺少时长帧数字段"),
            });
        }
        let code = code_str
            .parse::<u16>()
            .map_err(|_| CodecError::EdlSyntaxError {
                line: line_no,
                detail: format!("划像转场编号无效：「{}」", tokens[3]),
            })?;
        let dur = tokens[4]
            .parse::<u16>()
            .map_err(|_| CodecError::EdlSyntaxError {
                line: line_no,
                detail: format!("划像转场帧数无效：「{}」", tokens[4]),
            })?;
        (
            EdlTransition::Wipe {
                code,
                duration_frames: dur,
            },
            5_usize,
        )
    } else {
        return Err(CodecError::EdlSyntaxError {
            line: line_no,
            detail: format!("不支持的转场类型：「{}」", tokens[3]),
        });
    };

    if tokens.len() < tc_start_idx + 4 {
        return Err(CodecError::EdlSyntaxError {
            line: line_no,
            detail: String::from("事件行缺少完整的四段起止时间码"),
        });
    }

    let source_in = SmpteTimecode::parse(tokens[tc_start_idx], frame_rate, true)?;
    let source_out = SmpteTimecode::parse(tokens[tc_start_idx + 1], frame_rate, true)?;
    let record_in = SmpteTimecode::parse(tokens[tc_start_idx + 2], frame_rate, true)?;
    let record_out = SmpteTimecode::parse(tokens[tc_start_idx + 3], frame_rate, true)?;

    Ok(EdlEvent {
        event_number,
        reel_name,
        channel_mode,
        transition,
        source_in,
        source_out,
        record_in,
        record_out,
        clip_name: None,
        comment: None,
        locators: Vec::new(),
        extra_notes: BTreeMap::new(),
    })
}

fn validate_edl_event(
    ev: &EdlEvent,
    frame_rate: TimecodeRate,
    strict_duration_match: bool,
) -> Result<(), CodecError> {
    let s_in = ev.source_in.to_frame_index(frame_rate)?;
    let s_out = ev.source_out.to_frame_index(frame_rate)?;
    let r_in = ev.record_in.to_frame_index(frame_rate)?;
    let r_out = ev.record_out.to_frame_index(frame_rate)?;

    if s_out <= s_in {
        return Err(CodecError::EdlEventDurationError {
            event_number: ev.event_number,
            detail: String::from("源素材出点必须大于入点"),
        });
    }
    if r_out <= r_in {
        return Err(CodecError::EdlEventDurationError {
            event_number: ev.event_number,
            detail: String::from("时间线录制出点必须大于入点"),
        });
    }
    let src_dur = s_out - s_in;
    let rec_dur = r_out - r_in;
    if strict_duration_match && src_dur != rec_dur {
        return Err(CodecError::EdlEventDurationError {
            event_number: ev.event_number,
            detail: format!("源时长 {} 帧与录制时长 {} 帧不一致", src_dur, rec_dur),
        });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InteropFormat {
    Csv,
    Edl,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConversionResult {
    pub output_text: String,
    pub report: ValidationReport,
    pub marker_count: usize,
    pub region_count: usize,
}

pub fn convert_between_formats(
    input: &str,
    source_format: InteropFormat,
    target_format: InteropFormat,
    project_title: impl Into<String>,
    timebase: TimelineTimebase,
    csv_config: &CsvCodecConfig,
    edl_config: &EdlCodecConfig,
    policy: &ValidationPolicy,
) -> Result<ConversionResult, CodecError> {
    let set = match source_format {
        InteropFormat::Csv => CsvCodec::decode(input, project_title, timebase, csv_config)?,
        InteropFormat::Edl => {
            let doc = EdlCodec::decode_document(input, timebase.frame_rate, edl_config)?;
            EdlCodec::to_annotation_set(&doc, timebase)?
        }
    };
    let report = set.validate(policy);
    if !report.is_valid() {
        let first_msg = match report
            .diagnostics
            .iter()
            .find(|d| d.severity == DiagnosticSeverity::Error)
        {
            Some(d) => d.message.clone(),
            None => String::from("存在未知校验错误"),
        };
        return Err(CodecError::ValidationFailed {
            error_count: report.error_count,
            summary: first_msg,
        });
    }

    let output_text = match target_format {
        InteropFormat::Csv => CsvCodec::encode(&set, csv_config)?,
        InteropFormat::Edl => {
            let doc = EdlCodec::from_annotation_set(&set, edl_config)?;
            EdlCodec::encode_document(&doc, edl_config)?
        }
    };

    Ok(ConversionResult {
        output_text,
        report,
        marker_count: set.markers.len(),
        region_count: set.regions.len(),
    })
}

#[cfg(test)]
mod tests;
