use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_HOURS: u8 = 23;
const MAX_MINUTES: u8 = 59;
const MAX_SECONDS: u8 = 59;
const FRAMES_PER_10_MIN_DF: u64 = 17_982;
const FRAMES_PER_MIN_DF: u64 = 1_798;
const DROPPED_FRAMES_PER_MIN_DF: u64 = 2;
const DROPPED_FRAMES_PER_10_MIN_DF: u64 = 18;
const FULL_FRAME_SYSEX_LEN: usize = 10;
const SYSEX_START: u8 = 0xF0;
const SYSEX_END: u8 = 0xF7;
const SYSEX_UNIVERSAL_RT: u8 = 0x7F;
const SYSEX_SUB_ID_MTC: u8 = 0x01;
const SYSEX_SUB_ID_FULL_FRAME: u8 = 0x01;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmpteFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps30NonDrop,
}

impl SmpteFrameRate {
    pub fn from_mtc_code(code: u8) -> Result<Self, MtcLockError> {
        match code {
            0b00 => Ok(Self::Fps24),
            0b01 => Ok(Self::Fps25),
            0b10 => Ok(Self::Fps2997Drop),
            0b11 => Ok(Self::Fps30NonDrop),
            other => Err(MtcLockError::InvalidFrameRateCode(other)),
        }
    }

    pub fn mtc_code(self) -> u8 {
        match self {
            Self::Fps24 => 0b00,
            Self::Fps25 => 0b01,
            Self::Fps2997Drop => 0b10,
            Self::Fps30NonDrop => 0b11,
        }
    }

    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps30NonDrop => 30,
        }
    }

    pub fn effective_fps(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997Drop => 30_000.0 / 1_001.0,
            Self::Fps30NonDrop => 30.0,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn quarter_frame_duration_us(self) -> f64 {
        1_000_000.0 / (self.effective_fps() * 4.0)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Fps24 => "24fps",
            Self::Fps25 => "25fps",
            Self::Fps2997Drop => "29.97df",
            Self::Fps30NonDrop => "30ndf",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MtcLockError {
    InvalidFrameRateCode(u8),
    InvalidHours(u8),
    InvalidMinutes(u8),
    InvalidSeconds(u8),
    InvalidFrame {
        frame: u8,
        max_exclusive: u8,
    },
    InvalidDropFramePosition {
        minutes: u8,
        seconds: u8,
        frames: u8,
    },
    TimecodeOverflow(u64),
    InvalidQuarterFrameDataByte(u8),
    InvalidSysExFrame(&'static str),
    InvalidConfig(&'static str),
    NonMonotonicSamplePosition {
        previous: u64,
        current: u64,
    },
}

impl fmt::Display for MtcLockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFrameRateCode(code) => {
                write!(f, "无效的 MTC 帧率编码: {code}")
            }
            Self::InvalidHours(hours) => {
                write!(f, "小时超出有效范围 (0..=23): {hours}")
            }
            Self::InvalidMinutes(minutes) => {
                write!(f, "分钟超出有效范围 (0..=59): {minutes}")
            }
            Self::InvalidSeconds(seconds) => {
                write!(f, "秒超出有效范围 (0..=59): {seconds}")
            }
            Self::InvalidFrame {
                frame,
                max_exclusive,
            } => {
                write!(f, "帧号超出有效范围 (0..{max_exclusive}): {frame}")
            }
            Self::InvalidDropFramePosition {
                minutes,
                seconds,
                frames,
            } => {
                write!(
                    f,
                    "29.97df 丢帧位置非法: {minutes:02}:{seconds:02}:{frames:02}"
                )
            }
            Self::TimecodeOverflow(total) => {
                write!(f, "时间码总帧数超出 24 小时范围: {total}")
            }
            Self::InvalidQuarterFrameDataByte(byte) => {
                write!(f, "MTC 四分之一帧数据字节非法: 0x{byte:02X}")
            }
            Self::InvalidSysExFrame(reason) => {
                write!(f, "MTC 全帧 SysEx 报文非法: {reason}")
            }
            Self::InvalidConfig(reason) => {
                write!(f, "飞轮锁定配置非法: {reason}")
            }
            Self::NonMonotonicSamplePosition { previous, current } => {
                write!(f, "采样位置未单调递增: 前值 {previous}, 当前 {current}")
            }
        }
    }
}

impl std::error::Error for MtcLockError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub rate: SmpteFrameRate,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: SmpteFrameRate,
    ) -> Result<Self, MtcLockError> {
        let tc = Self {
            hours,
            minutes,
            seconds,
            frames,
            rate,
        };
        tc.validate()?;
        Ok(tc)
    }

    pub fn validate(&self) -> Result<(), MtcLockError> {
        if self.hours > MAX_HOURS {
            return Err(MtcLockError::InvalidHours(self.hours));
        }
        if self.minutes > MAX_MINUTES {
            return Err(MtcLockError::InvalidMinutes(self.minutes));
        }
        if self.seconds > MAX_SECONDS {
            return Err(MtcLockError::InvalidSeconds(self.seconds));
        }
        let max_exclusive = self.rate.nominal_fps();
        if self.frames >= max_exclusive {
            return Err(MtcLockError::InvalidFrame {
                frame: self.frames,
                max_exclusive,
            });
        }
        if self.rate.is_drop_frame()
            && self.minutes % 10 != 0
            && self.seconds == 0
            && self.frames < 2
        {
            return Err(MtcLockError::InvalidDropFramePosition {
                minutes: self.minutes,
                seconds: self.seconds,
                frames: self.frames,
            });
        }
        Ok(())
    }

    pub fn to_total_frames(&self) -> Result<u64, MtcLockError> {
        self.validate()?;
        let fps = u64::from(self.rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        let linear = ((h * 3_600) + (m * 60) + s) * fps + f;
        if self.rate.is_drop_frame() {
            let total_minutes = (h * 60) + m;
            let dropped = DROPPED_FRAMES_PER_MIN_DF * (total_minutes - (total_minutes / 10));
            Ok(linear - dropped)
        } else {
            Ok(linear)
        }
    }

    pub fn from_total_frames(total: u64, rate: SmpteFrameRate) -> Result<Self, MtcLockError> {
        let fps = u64::from(rate.nominal_fps());
        let adjusted = if rate.is_drop_frame() {
            let ten_min_blocks = total / FRAMES_PER_10_MIN_DF;
            let rem = total % FRAMES_PER_10_MIN_DF;
            let extra = if rem < DROPPED_FRAMES_PER_MIN_DF {
                DROPPED_FRAMES_PER_10_MIN_DF * ten_min_blocks
            } else {
                DROPPED_FRAMES_PER_10_MIN_DF * ten_min_blocks
                    + DROPPED_FRAMES_PER_MIN_DF
                        * ((rem - DROPPED_FRAMES_PER_MIN_DF) / FRAMES_PER_MIN_DF)
            };
            total
                .checked_add(extra)
                .ok_or(MtcLockError::TimecodeOverflow(total))?
        } else {
            total
        };
        let frames = (adjusted % fps) as u8;
        let total_seconds = adjusted / fps;
        let seconds = (total_seconds % 60) as u8;
        let total_minutes = total_seconds / 60;
        let minutes = (total_minutes % 60) as u8;
        let hours_u64 = total_minutes / 60;
        if hours_u64 > u64::from(MAX_HOURS) {
            return Err(MtcLockError::TimecodeOverflow(total));
        }
        Self::new(hours_u64 as u8, minutes, seconds, frames, rate)
    }

    pub fn to_seconds_f64(&self) -> Result<f64, MtcLockError> {
        let total = self.to_total_frames()?;
        Ok(total as f64 / self.rate.effective_fps())
    }

    pub fn add_frames(&self, delta: u64) -> Result<Self, MtcLockError> {
        let base = self.to_total_frames()?;
        let next = base
            .checked_add(delta)
            .ok_or(MtcLockError::TimecodeOverflow(base))?;
        Self::from_total_frames(next, self.rate)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MtcDirection {
    Forward,
    Reverse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MtcQuarterFrame {
    pub piece_type: u8,
    pub nibble: u8,
    pub timestamp_samples: u64,
}

impl MtcQuarterFrame {
    pub fn from_data_byte(data_byte: u8, timestamp_samples: u64) -> Result<Self, MtcLockError> {
        if (data_byte & 0x80) != 0 {
            return Err(MtcLockError::InvalidQuarterFrameDataByte(data_byte));
        }
        Ok(Self {
            piece_type: (data_byte >> 4) & 0x07,
            nibble: data_byte & 0x0F,
            timestamp_samples,
        })
    }

    pub fn to_data_byte(self) -> u8 {
        ((self.piece_type & 0x07) << 4) | (self.nibble & 0x0F)
    }
}

#[derive(Debug, Clone)]
pub struct MtcQuarterFrameAssembler {
    nibbles: [Option<u8>; 8],
    direction: Option<MtcDirection>,
    expected_next: Option<u8>,
    last_timestamp_samples: Option<u64>,
    sequence_errors: u64,
    completed_frames: u64,
    compensate_forward_offset: bool,
}

impl MtcQuarterFrameAssembler {
    pub fn new(compensate_forward_offset: bool) -> Self {
        Self {
            nibbles: [None; 8],
            direction: None,
            expected_next: None,
            last_timestamp_samples: None,
            sequence_errors: 0,
            completed_frames: 0,
            compensate_forward_offset,
        }
    }

    pub fn reset(&mut self) {
        self.nibbles = [None; 8];
        self.direction = None;
        self.expected_next = None;
    }

    pub fn direction(&self) -> Option<MtcDirection> {
        self.direction
    }

    pub fn sequence_errors(&self) -> u64 {
        self.sequence_errors
    }

    pub fn completed_frames(&self) -> u64 {
        self.completed_frames
    }

    pub fn push(&mut self, qf: MtcQuarterFrame) -> Result<Option<SmpteTimecode>, MtcLockError> {
        if qf.piece_type > 7 {
            return Err(MtcLockError::InvalidQuarterFrameDataByte(qf.to_data_byte()));
        }
        if let Some(prev_ts) = self.last_timestamp_samples
            && qf.timestamp_samples < prev_ts
        {
            return Err(MtcLockError::NonMonotonicSamplePosition {
                previous: prev_ts,
                current: qf.timestamp_samples,
            });
        }
        self.last_timestamp_samples = Some(qf.timestamp_samples);

        match self.expected_next {
            None => {
                if qf.piece_type == 0 {
                    self.direction = Some(MtcDirection::Forward);
                } else if qf.piece_type == 7 {
                    self.direction = Some(MtcDirection::Reverse);
                } else {
                    self.sequence_errors += 1;
                    return Ok(None);
                }
            }
            Some(expected) if qf.piece_type != expected => {
                self.sequence_errors += 1;
                self.reset();
                if qf.piece_type == 0 {
                    self.direction = Some(MtcDirection::Forward);
                } else if qf.piece_type == 7 {
                    self.direction = Some(MtcDirection::Reverse);
                } else {
                    return Ok(None);
                }
            }
            Some(_) => {}
        }

        self.nibbles[usize::from(qf.piece_type)] = Some(qf.nibble & 0x0F);

        match self.direction {
            Some(MtcDirection::Forward) => {
                if qf.piece_type == 7 {
                    let tc = self.assemble_current(true)?;
                    self.completed_frames += 1;
                    self.nibbles = [None; 8];
                    self.expected_next = Some(0);
                    return Ok(Some(tc));
                }
                self.expected_next = Some(qf.piece_type + 1);
            }
            Some(MtcDirection::Reverse) => {
                if qf.piece_type == 0 {
                    let tc = self.assemble_current(false)?;
                    self.completed_frames += 1;
                    self.nibbles = [None; 8];
                    self.expected_next = Some(7);
                    return Ok(Some(tc));
                }
                self.expected_next = Some(qf.piece_type - 1);
            }
            None => {}
        }

        Ok(None)
    }

    fn assemble_current(&self, forward: bool) -> Result<SmpteTimecode, MtcLockError> {
        let mut n = [0u8; 8];
        for (idx, slot) in self.nibbles.iter().enumerate() {
            n[idx] = slot.ok_or(MtcLockError::InvalidQuarterFrameDataByte(idx as u8))?;
        }
        let frames = (n[0] & 0x0F) | ((n[1] & 0x01) << 4);
        let seconds = (n[2] & 0x0F) | ((n[3] & 0x03) << 4);
        let minutes = (n[4] & 0x0F) | ((n[5] & 0x03) << 4);
        let hours = (n[6] & 0x0F) | ((n[7] & 0x01) << 4);
        let rate_code = (n[7] >> 1) & 0x03;
        let rate = SmpteFrameRate::from_mtc_code(rate_code)?;
        let raw_tc = SmpteTimecode::new(hours, minutes, seconds, frames, rate)?;
        if forward && self.compensate_forward_offset {
            raw_tc.add_frames(2)
        } else {
            Ok(raw_tc)
        }
    }
}

pub fn decode_full_frame_sysex(bytes: &[u8]) -> Result<SmpteTimecode, MtcLockError> {
    if bytes.len() != FULL_FRAME_SYSEX_LEN {
        return Err(MtcLockError::InvalidSysExFrame("长度必须为 10 字节"));
    }
    if bytes[0] != SYSEX_START || bytes[9] != SYSEX_END {
        return Err(MtcLockError::InvalidSysExFrame("首尾字节必须为 F0/F7"));
    }
    if bytes[1] != SYSEX_UNIVERSAL_RT {
        return Err(MtcLockError::InvalidSysExFrame("非通用实时 SysEx 标识"));
    }
    if bytes[3] != SYSEX_SUB_ID_MTC || bytes[4] != SYSEX_SUB_ID_FULL_FRAME {
        return Err(MtcLockError::InvalidSysExFrame("非 MTC 全帧子标识"));
    }
    let hr_byte = bytes[5];
    let rate_code = (hr_byte >> 5) & 0x03;
    let hours = hr_byte & 0x1F;
    let minutes = bytes[6] & 0x3F;
    let seconds = bytes[7] & 0x3F;
    let frames = bytes[8] & 0x1F;
    let rate = SmpteFrameRate::from_mtc_code(rate_code)?;
    SmpteTimecode::new(hours, minutes, seconds, frames, rate)
}

pub fn encode_quarter_frames(
    tc: &SmpteTimecode,
    start_sample: u64,
    sample_rate: u32,
) -> Result<[MtcQuarterFrame; 8], MtcLockError> {
    if sample_rate == 0 {
        return Err(MtcLockError::InvalidConfig("采样率必须大于 0"));
    }
    tc.validate()?;
    let samples_per_qf = f64::from(sample_rate) / (tc.rate.effective_fps() * 4.0);
    let nibbles = [
        tc.frames & 0x0F,
        (tc.frames >> 4) & 0x01,
        tc.seconds & 0x0F,
        (tc.seconds >> 4) & 0x03,
        tc.minutes & 0x0F,
        (tc.minutes >> 4) & 0x03,
        tc.hours & 0x0F,
        ((tc.rate.mtc_code() & 0x03) << 1) | ((tc.hours >> 4) & 0x01),
    ];
    let mut out = [MtcQuarterFrame {
        piece_type: 0,
        nibble: 0,
        timestamp_samples: start_sample,
    }; 8];
    for (idx, nibble) in nibbles.into_iter().enumerate() {
        let offset = (idx as f64 * samples_per_qf).round() as u64;
        out[idx] = MtcQuarterFrame {
            piece_type: idx as u8,
            nibble,
            timestamp_samples: start_sample.saturating_add(offset),
        };
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LockState {
    Unlocked,
    Acquiring,
    Locked,
    Flywheel,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlywheelConfig {
    pub sample_rate: u32,
    pub lock_confirm_frames: u32,
    pub jitter_tolerance_samples: u64,
    pub max_dropouts_before_lost: u32,
    pub max_drift_ppm: f64,
}

impl FlywheelConfig {
    pub fn validate(&self) -> Result<(), MtcLockError> {
        if self.sample_rate == 0 {
            return Err(MtcLockError::InvalidConfig("采样率必须大于 0"));
        }
        if self.lock_confirm_frames == 0 {
            return Err(MtcLockError::InvalidConfig("锁定确认帧数必须大于 0"));
        }
        if self.max_dropouts_before_lost == 0 {
            return Err(MtcLockError::InvalidConfig("失锁前允许丢帧数必须大于 0"));
        }
        if !self.max_drift_ppm.is_finite() || self.max_drift_ppm <= 0.0 {
            return Err(MtcLockError::InvalidConfig("最大漂移限幅必须为正有限数"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FlywheelStatus {
    pub state: LockState,
    pub estimated_timecode: SmpteTimecode,
    pub phase_error_samples: i64,
    pub consecutive_locked: u32,
    pub consecutive_dropouts: u32,
    pub slew_ppm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MtcAuditReport {
    pub state: LockState,
    pub total_updates: u64,
    pub total_dropouts: u64,
    pub seen_rate_codes: BTreeSet<u8>,
    pub state_history: BTreeMap<u64, LockState>,
    pub slew_ppm: f64,
}

#[derive(Debug, Clone)]
pub struct MtcFlywheelController {
    config: FlywheelConfig,
    rate: SmpteFrameRate,
    state: LockState,
    last_timecode: Option<SmpteTimecode>,
    last_sample_pos: u64,
    consecutive_valid: u32,
    consecutive_dropouts: u32,
    total_updates: u64,
    total_dropouts: u64,
    phase_error_samples: i64,
    slew_ppm: f64,
    seen_rate_codes: BTreeSet<u8>,
    state_history: BTreeMap<u64, LockState>,
}

impl MtcFlywheelController {
    pub fn new(config: FlywheelConfig, rate: SmpteFrameRate) -> Result<Self, MtcLockError> {
        config.validate()?;
        Ok(Self {
            config,
            rate,
            state: LockState::Unlocked,
            last_timecode: None,
            last_sample_pos: 0,
            consecutive_valid: 0,
            consecutive_dropouts: 0,
            total_updates: 0,
            total_dropouts: 0,
            phase_error_samples: 0,
            slew_ppm: 0.0,
            seen_rate_codes: BTreeSet::new(),
            state_history: BTreeMap::new(),
        })
    }

    pub fn state(&self) -> LockState {
        self.state
    }

    fn record_state(&mut self, sample_pos: u64, next_state: LockState) {
        if self.state != next_state {
            self.state = next_state;
            self.state_history.insert(sample_pos, next_state);
        }
    }

    pub fn on_timecode(
        &mut self,
        tc: SmpteTimecode,
        sample_pos: u64,
    ) -> Result<FlywheelStatus, MtcLockError> {
        tc.validate()?;
        if self.last_timecode.is_some() && sample_pos < self.last_sample_pos {
            return Err(MtcLockError::NonMonotonicSamplePosition {
                previous: self.last_sample_pos,
                current: sample_pos,
            });
        }
        self.seen_rate_codes.insert(tc.rate.mtc_code());
        self.rate = tc.rate;
        self.total_updates += 1;
        self.consecutive_dropouts = 0;

        let mut phase_error = 0i64;
        let mut slew_ppm = 0.0f64;

        if let Some(prev_tc) = self.last_timecode {
            let prev_frames = prev_tc.to_total_frames()? as i128;
            let curr_frames = tc.to_total_frames()? as i128;
            let delta_frames = curr_frames - prev_frames;
            let delta_samples = (sample_pos - self.last_sample_pos) as i128;
            let expected_samples = ((delta_frames as f64 / tc.rate.effective_fps())
                * f64::from(self.config.sample_rate))
            .round() as i128;
            let raw_err = delta_samples - expected_samples;
            phase_error = raw_err.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
            if expected_samples > 0 {
                let raw_ppm = (phase_error as f64 / expected_samples as f64) * 1_000_000.0;
                slew_ppm = raw_ppm.clamp(-self.config.max_drift_ppm, self.config.max_drift_ppm);
            }
            if delta_frames > 0
                && phase_error.unsigned_abs() <= self.config.jitter_tolerance_samples
            {
                self.consecutive_valid = self.consecutive_valid.saturating_add(1);
            } else {
                self.consecutive_valid = 1;
            }
        } else {
            self.consecutive_valid = 1;
        }

        self.last_timecode = Some(tc);
        self.last_sample_pos = sample_pos;
        self.phase_error_samples = phase_error;
        self.slew_ppm = slew_ppm;

        let next_state = if self.consecutive_valid >= self.config.lock_confirm_frames {
            LockState::Locked
        } else {
            LockState::Acquiring
        };
        self.record_state(sample_pos, next_state);

        Ok(FlywheelStatus {
            state: self.state,
            estimated_timecode: tc,
            phase_error_samples: self.phase_error_samples,
            consecutive_locked: self.consecutive_valid,
            consecutive_dropouts: self.consecutive_dropouts,
            slew_ppm: self.slew_ppm,
        })
    }

    pub fn on_timeout(&mut self, sample_pos: u64) -> Result<FlywheelStatus, MtcLockError> {
        let base_tc = self
            .last_timecode
            .ok_or(MtcLockError::InvalidConfig("尚无基准时间码，无法进入飞轮"))?;
        if sample_pos < self.last_sample_pos {
            return Err(MtcLockError::NonMonotonicSamplePosition {
                previous: self.last_sample_pos,
                current: sample_pos,
            });
        }
        self.consecutive_dropouts = self.consecutive_dropouts.saturating_add(1);
        self.total_dropouts = self.total_dropouts.saturating_add(1);
        self.consecutive_valid = 0;

        let elapsed_samples = sample_pos - self.last_sample_pos;
        let elapsed_frames = ((elapsed_samples as f64 / f64::from(self.config.sample_rate))
            * self.rate.effective_fps())
        .round() as u64;
        let estimated = base_tc.add_frames(elapsed_frames)?;

        let next_state = if self.consecutive_dropouts >= self.config.max_dropouts_before_lost {
            LockState::Lost
        } else {
            LockState::Flywheel
        };
        self.record_state(sample_pos, next_state);

        Ok(FlywheelStatus {
            state: self.state,
            estimated_timecode: estimated,
            phase_error_samples: self.phase_error_samples,
            consecutive_locked: self.consecutive_valid,
            consecutive_dropouts: self.consecutive_dropouts,
            slew_ppm: self.slew_ppm,
        })
    }

    pub fn force_resync(
        &mut self,
        tc: SmpteTimecode,
        sample_pos: u64,
    ) -> Result<FlywheelStatus, MtcLockError> {
        tc.validate()?;
        self.seen_rate_codes.insert(tc.rate.mtc_code());
        self.rate = tc.rate;
        self.last_timecode = Some(tc);
        self.last_sample_pos = sample_pos;
        self.consecutive_valid = 1;
        self.consecutive_dropouts = 0;
        self.phase_error_samples = 0;
        self.slew_ppm = 0.0;
        self.record_state(sample_pos, LockState::Acquiring);
        Ok(FlywheelStatus {
            state: self.state,
            estimated_timecode: tc,
            phase_error_samples: 0,
            consecutive_locked: 1,
            consecutive_dropouts: 0,
            slew_ppm: 0.0,
        })
    }

    pub fn build_audit_report(&self) -> MtcAuditReport {
        MtcAuditReport {
            state: self.state,
            total_updates: self.total_updates,
            total_dropouts: self.total_dropouts,
            seen_rate_codes: self.seen_rate_codes.clone(),
            state_history: self.state_history.clone(),
            slew_ppm: self.slew_ppm,
        }
    }
}

#[cfg(test)]
mod tests;
