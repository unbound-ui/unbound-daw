use std::fmt;

use serde::{Deserialize, Serialize};

use crate::film_timecode::error::FilmTimecodeError;
use crate::film_timecode::frame_rate::{FilmFrameRate, SubframeMode};
use crate::timebase::{SampleFrame, SampleRate};

const FRAMES_PER_10_MIN_DF: u64 = 17_982;
const FRAMES_PER_MIN_DF: u64 = 1_798;
const DROPPED_FRAMES_PER_MIN: u64 = 2;
const DROPPED_FRAMES_PER_10_MIN: u64 = 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub subframes: u8,
    pub rate: FilmFrameRate,
    pub subframe_mode: SubframeMode,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        subframes: u8,
        rate: FilmFrameRate,
        subframe_mode: SubframeMode,
    ) -> Result<Self, FilmTimecodeError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
            rate,
            subframe_mode,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub const fn zero(rate: FilmFrameRate, subframe_mode: SubframeMode) -> Self {
        Self {
            hours: 0,
            minutes: 0,
            seconds: 0,
            frames: 0,
            subframes: 0,
            rate,
            subframe_mode,
        }
    }

    pub fn validate(&self) -> Result<(), FilmTimecodeError> {
        if self.hours >= 24 {
            return Err(FilmTimecodeError::InvalidHours { hours: self.hours });
        }
        if self.minutes >= 60 {
            return Err(FilmTimecodeError::InvalidMinutes {
                minutes: self.minutes,
            });
        }
        if self.seconds >= 60 {
            return Err(FilmTimecodeError::InvalidSeconds {
                seconds: self.seconds,
            });
        }
        let nominal_fps = self.rate.nominal_fps();
        if self.frames >= nominal_fps {
            return Err(FilmTimecodeError::InvalidFrames {
                frames: self.frames,
                nominal_fps,
                rate: self.rate,
            });
        }
        let spf = self.subframe_mode.subframes_per_frame();
        if self.subframes >= spf {
            return Err(FilmTimecodeError::InvalidSubframes {
                subframes: self.subframes,
                subframes_per_frame: spf,
            });
        }
        if self.rate.is_drop_frame()
            && self.seconds == 0
            && !self.minutes.is_multiple_of(10)
            && self.frames < 2
        {
            return Err(FilmTimecodeError::DroppedFrame {
                hours: self.hours,
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn format_hmsf(&self) -> String {
        let sep = self.rate.frame_separator();
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }

    pub fn format_with_subframes(&self) -> String {
        let sep = self.rate.frame_separator();
        format!(
            "{:02}:{:02}:{:02}{}{:02}.{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames, self.subframes
        )
    }
}

impl fmt::Display for SmpteTimecode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sep = self.rate.frame_separator();
        write!(
            f,
            "{:02}:{:02}:{:02}{}{:02}.{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames, self.subframes
        )
    }
}

pub fn tc_to_total_frames(tc: SmpteTimecode) -> Result<u64, FilmTimecodeError> {
    tc.validate()?;
    let total_minutes = u64::from(tc.hours) * 60 + u64::from(tc.minutes);
    let nominal = u64::from(tc.rate.nominal_fps());
    let raw_frames =
        ((total_minutes * 60) + u64::from(tc.seconds)) * nominal + u64::from(tc.frames);
    if tc.rate.is_drop_frame() {
        let dropped = DROPPED_FRAMES_PER_MIN * (total_minutes - (total_minutes / 10));
        Ok(raw_frames - dropped)
    } else {
        Ok(raw_frames)
    }
}

pub fn total_frames_to_tc(
    total_frames: u64,
    rate: FilmFrameRate,
    subframe_mode: SubframeMode,
) -> Result<SmpteTimecode, FilmTimecodeError> {
    let max_exclusive = rate.frames_per_day();
    if total_frames >= max_exclusive {
        return Err(FilmTimecodeError::FrameOutOfRange {
            frame: total_frames,
            max_exclusive,
        });
    }
    let adjusted = if rate.is_drop_frame() {
        let d = total_frames / FRAMES_PER_10_MIN_DF;
        let m = total_frames % FRAMES_PER_10_MIN_DF;
        if m < DROPPED_FRAMES_PER_MIN {
            total_frames + DROPPED_FRAMES_PER_10_MIN * d
        } else {
            total_frames
                + DROPPED_FRAMES_PER_10_MIN * d
                + DROPPED_FRAMES_PER_MIN * ((m - DROPPED_FRAMES_PER_MIN) / FRAMES_PER_MIN_DF)
        }
    } else {
        total_frames
    };
    let nominal = u64::from(rate.nominal_fps());
    let frames = (adjusted % nominal) as u8;
    let total_seconds = adjusted / nominal;
    let seconds = (total_seconds % 60) as u8;
    let total_minutes = total_seconds / 60;
    let minutes = (total_minutes % 60) as u8;
    let hours = (total_minutes / 60) as u8;
    SmpteTimecode::new(hours, minutes, seconds, frames, 0, rate, subframe_mode)
}

pub fn tc_to_total_subframes(tc: SmpteTimecode) -> Result<u128, FilmTimecodeError> {
    let total_frames = u128::from(tc_to_total_frames(tc)?);
    let spf = u128::from(tc.subframe_mode.subframes_per_frame());
    total_frames
        .checked_mul(spf)
        .and_then(|v| v.checked_add(u128::from(tc.subframes)))
        .ok_or(FilmTimecodeError::ArithmeticOverflow)
}

pub fn total_subframes_to_tc(
    total_subframes: u128,
    rate: FilmFrameRate,
    subframe_mode: SubframeMode,
) -> Result<SmpteTimecode, FilmTimecodeError> {
    let spf = u128::from(subframe_mode.subframes_per_frame());
    let max_exclusive = u128::from(rate.frames_per_day())
        .checked_mul(spf)
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    if total_subframes >= max_exclusive {
        return Err(FilmTimecodeError::SubframeOutOfRange {
            subframe: total_subframes,
            max_exclusive,
        });
    }
    let total_frames_u128 = total_subframes / spf;
    let total_frames =
        u64::try_from(total_frames_u128).map_err(|_| FilmTimecodeError::ArithmeticOverflow)?;
    let subframes = (total_subframes % spf) as u8;
    let mut tc = total_frames_to_tc(total_frames, rate, subframe_mode)?;
    tc.subframes = subframes;
    tc.validate()?;
    Ok(tc)
}

fn div_round_nearest_u128(numerator: u128, denominator: u128) -> Result<u128, FilmTimecodeError> {
    let quotient = numerator
        .checked_div(denominator)
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    let remainder = numerator
        .checked_rem(denominator)
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    let doubled_remainder = remainder
        .checked_mul(2)
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    if doubled_remainder >= denominator {
        quotient
            .checked_add(1)
            .ok_or(FilmTimecodeError::ArithmeticOverflow)
    } else {
        Ok(quotient)
    }
}

pub fn tc_to_sample_frame(
    tc: SmpteTimecode,
    sample_rate: SampleRate,
) -> Result<SampleFrame, FilmTimecodeError> {
    let total_subframes = tc_to_total_subframes(tc)?;
    let spf = u128::from(tc.subframe_mode.subframes_per_frame());
    let numerator = total_subframes
        .checked_mul(tc.rate.rate_denominator())
        .and_then(|v| v.checked_mul(u128::from(sample_rate.get())))
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    let denominator = tc
        .rate
        .rate_numerator()
        .checked_mul(spf)
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    let rounded = div_round_nearest_u128(numerator, denominator)?;
    let sample_u64 = u64::try_from(rounded).map_err(|_| FilmTimecodeError::ArithmeticOverflow)?;
    Ok(SampleFrame::new(sample_u64))
}

pub fn sample_frame_to_tc(
    sample_frame: SampleFrame,
    sample_rate: SampleRate,
    rate: FilmFrameRate,
    subframe_mode: SubframeMode,
) -> Result<SmpteTimecode, FilmTimecodeError> {
    let spf = u128::from(subframe_mode.subframes_per_frame());
    let numerator = u128::from(sample_frame.get())
        .checked_mul(rate.rate_numerator())
        .and_then(|v| v.checked_mul(spf))
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    let denominator = u128::from(sample_rate.get())
        .checked_mul(rate.rate_denominator())
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    let total_subframes = div_round_nearest_u128(numerator, denominator)?;
    total_subframes_to_tc(total_subframes, rate, subframe_mode)
}

pub fn apply_frame_offset(
    tc: SmpteTimecode,
    frame_offset: i64,
) -> Result<SmpteTimecode, FilmTimecodeError> {
    let base_frames = i128::from(tc_to_total_frames(tc)?);
    let offset = i128::from(frame_offset);
    let max_exclusive = i128::from(tc.rate.frames_per_day());
    let target = base_frames
        .checked_add(offset)
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    if target < 0 || target >= max_exclusive {
        return Err(FilmTimecodeError::OffsetOutOfRange {
            base: base_frames,
            offset,
            max_exclusive,
        });
    }
    let target_u64 = u64::try_from(target).map_err(|_| FilmTimecodeError::ArithmeticOverflow)?;
    let mut shifted = total_frames_to_tc(target_u64, tc.rate, tc.subframe_mode)?;
    shifted.subframes = tc.subframes;
    shifted.validate()?;
    Ok(shifted)
}

pub fn apply_subframe_offset(
    tc: SmpteTimecode,
    subframe_offset: i128,
) -> Result<SmpteTimecode, FilmTimecodeError> {
    let base_subframes = i128::try_from(tc_to_total_subframes(tc)?)
        .map_err(|_| FilmTimecodeError::ArithmeticOverflow)?;
    let spf = i128::from(tc.subframe_mode.subframes_per_frame());
    let max_exclusive = i128::from(tc.rate.frames_per_day())
        .checked_mul(spf)
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    let target = base_subframes
        .checked_add(subframe_offset)
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    if target < 0 || target >= max_exclusive {
        return Err(FilmTimecodeError::OffsetOutOfRange {
            base: base_subframes,
            offset: subframe_offset,
            max_exclusive,
        });
    }
    let target_u128 = u128::try_from(target).map_err(|_| FilmTimecodeError::ArithmeticOverflow)?;
    total_subframes_to_tc(target_u128, tc.rate, tc.subframe_mode)
}

const fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn tc_to_seconds_rational(tc: SmpteTimecode) -> Result<(u128, u128), FilmTimecodeError> {
    let total_subframes = tc_to_total_subframes(tc)?;
    let spf = u128::from(tc.subframe_mode.subframes_per_frame());
    let num = total_subframes
        .checked_mul(tc.rate.rate_denominator())
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    let den = tc
        .rate
        .rate_numerator()
        .checked_mul(spf)
        .ok_or(FilmTimecodeError::ArithmeticOverflow)?;
    let g = gcd_u128(num, den);
    match (num.checked_div(g), den.checked_div(g)) {
        (Some(rn), Some(rd)) => Ok((rn, rd)),
        _ => Ok((0, 1)),
    }
}

pub fn parse_smpte_timecode(
    input: &str,
    rate: FilmFrameRate,
    subframe_mode: SubframeMode,
) -> Result<SmpteTimecode, FilmTimecodeError> {
    let trimmed = input.trim();
    let (main_part, sub_part) = match trimmed.split_once('.') {
        Some((m, s)) => (m, Some(s)),
        None => (trimmed, None),
    };
    let expected_sep = rate.frame_separator();
    let parts: Vec<&str> = main_part.split([':', ';']).collect();
    if parts.len() != 4 {
        return Err(FilmTimecodeError::ParseError {
            input: input.to_string(),
        });
    }
    let sep_positions: Vec<(usize, char)> = main_part
        .char_indices()
        .filter(|&(_, c)| c == ':' || c == ';')
        .collect();
    if sep_positions.len() != 3
        || sep_positions[0].1 != ':'
        || sep_positions[1].1 != ':'
        || sep_positions[2].1 != expected_sep
    {
        return Err(FilmTimecodeError::ParseError {
            input: input.to_string(),
        });
    }
    let parse_u8 = |s: &str| -> Result<u8, FilmTimecodeError> {
        if s.is_empty() || s.len() > 2 || !s.bytes().all(|b| b.is_ascii_digit()) {
            return Err(FilmTimecodeError::ParseError {
                input: input.to_string(),
            });
        }
        s.parse::<u8>().map_err(|_| FilmTimecodeError::ParseError {
            input: input.to_string(),
        })
    };
    let hours = parse_u8(parts[0])?;
    let minutes = parse_u8(parts[1])?;
    let seconds = parse_u8(parts[2])?;
    let frames = parse_u8(parts[3])?;
    let subframes = match sub_part {
        Some(s) => parse_u8(s)?,
        None => 0,
    };
    SmpteTimecode::new(
        hours,
        minutes,
        seconds,
        frames,
        subframes,
        rate,
        subframe_mode,
    )
}
