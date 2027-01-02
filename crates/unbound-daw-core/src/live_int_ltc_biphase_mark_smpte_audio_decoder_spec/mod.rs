use std::collections::{BTreeMap, BTreeSet};

const LTC_FRAME_BITS: usize = 80;
const LTC_SYNC_WORD_BITS: usize = 16;
const LTC_SYNC_START_BIT: usize = 64;
const LTC_SYNC_FORWARD: u16 = 0xBFFC;
const LTC_SYNC_REVERSE: u16 = 0x3FFD;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LtcDecodeError {
    InvalidSampleRate,
    InvalidFrameRate,
    BufferTooShort,
    InvalidFrameLength,
    InvalidSyncWord,
    InvalidBcdDigit,
    InvalidTimecodeValue,
    InvalidDropFramePosition,
    PhaseTransitionOutOfRange,
    HalfBitMissing,
    InvalidToleranceRatio,
    InvalidAmplitude,
}

impl core::fmt::Display for LtcDecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须大于零",
            Self::InvalidFrameRate => "帧率不受支持",
            Self::BufferTooShort => "音频缓冲区样本数不足以完成解码",
            Self::InvalidFrameLength => "时间码帧位长度必须为 80 位",
            Self::InvalidSyncWord => "未检测到合法的 LTC 同步字",
            Self::InvalidBcdDigit => "BCD 时间码字段超出合法范围",
            Self::InvalidTimecodeValue => "时间码数值超出对应帧率范围",
            Self::InvalidDropFramePosition => "丢帧时间码在非十分钟整点禁止出现 00 或 01 帧",
            Self::PhaseTransitionOutOfRange => "双相标码跳变间隔超出容差范围",
            Self::HalfBitMissing => "双相标码位周期内缺少预期的半位跳变",
            Self::InvalidToleranceRatio => "双相标码容差比例必须在开区间 0 到 0.5 内",
            Self::InvalidAmplitude => "调制幅度必须在区间 0 到 1 内且为有限数值",
        };
        f.write_str(msg)
    }
}

impl std::error::Error for LtcDecodeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LtcFrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
}

impl LtcFrameRate {
    pub fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn exact_rate_hz(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997Drop | Self::Fps2997NonDrop => 30_000.0 / 1_001.0,
            Self::Fps30 => 30.0,
        }
    }

    pub fn bit_rate_hz(self) -> f64 {
        self.exact_rate_hz() * (LTC_FRAME_BITS as f64)
    }

    pub fn polarity_bit_index(self) -> usize {
        match self {
            Self::Fps25 => 27,
            Self::Fps24 | Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 59,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LtcPlaybackDirection {
    Forward,
    Reverse,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BiphaseTransitionKind {
    FullBitZero,
    HalfBitOne,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LtcSyncMatch {
    pub direction: LtcPlaybackDirection,
    pub sync_word: u16,
    pub hamming_distance: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LtcTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
    pub color_frame: bool,
    pub binary_group_flags: [bool; 3],
    pub user_bits: [u8; 8],
    pub polarity_correction: bool,
}

impl LtcTimecode {
    pub fn simple(hours: u8, minutes: u8, seconds: u8, frames: u8, drop_frame: bool) -> Self {
        Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame,
            color_frame: false,
            binary_group_flags: [false; 3],
            user_bits: [0; 8],
            polarity_correction: false,
        }
    }

    pub fn format_display(&self) -> String {
        let sep = if self.drop_frame { ';' } else { ':' };
        format!(
            "{:02}:{:02}:{:02}{}{:02}",
            self.hours, self.minutes, self.seconds, sep, self.frames
        )
    }

    pub fn validate(&self, rate: LtcFrameRate) -> Result<(), LtcDecodeError> {
        if self.hours > 23 || self.minutes > 59 || self.seconds > 59 {
            return Err(LtcDecodeError::InvalidTimecodeValue);
        }
        if self.frames >= rate.nominal_fps() {
            return Err(LtcDecodeError::InvalidTimecodeValue);
        }
        for nibble in self.user_bits {
            if nibble > 0x0F {
                return Err(LtcDecodeError::InvalidBcdDigit);
            }
        }
        if self.drop_frame && !rate.is_drop_frame() {
            return Err(LtcDecodeError::InvalidTimecodeValue);
        }
        validate_drop_frame_timecode(self.hours, self.minutes, self.seconds, self.frames, rate)
    }

    pub fn to_total_frames(&self, rate: LtcFrameRate) -> Result<u64, LtcDecodeError> {
        self.validate(rate)?;
        let fps = u64::from(rate.nominal_fps());
        let h = u64::from(self.hours);
        let m = u64::from(self.minutes);
        let s = u64::from(self.seconds);
        let f = u64::from(self.frames);
        let total_minutes = h * 60 + m;
        let base = ((total_minutes * 60) + s) * fps + f;
        if rate.is_drop_frame() {
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            Ok(base.saturating_sub(dropped))
        } else {
            Ok(base)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LtcDecoderConfig {
    pub sample_rate_hz: u32,
    pub frame_rate: LtcFrameRate,
    pub zero_cross_hysteresis: f32,
    pub timing_tolerance_ratio: f64,
    pub max_sync_bit_errors: u8,
    pub allow_reverse_decode: bool,
    pub min_lock_frames: u32,
}

impl LtcDecoderConfig {
    pub fn default_for(
        sample_rate_hz: u32,
        frame_rate: LtcFrameRate,
    ) -> Result<Self, LtcDecodeError> {
        if sample_rate_hz == 0 {
            return Err(LtcDecodeError::InvalidSampleRate);
        }
        Ok(Self {
            sample_rate_hz,
            frame_rate,
            zero_cross_hysteresis: 0.02,
            timing_tolerance_ratio: 0.35,
            max_sync_bit_errors: 0,
            allow_reverse_decode: true,
            min_lock_frames: 2,
        })
    }

    pub fn validate(&self) -> Result<(), LtcDecodeError> {
        if self.sample_rate_hz == 0 {
            return Err(LtcDecodeError::InvalidSampleRate);
        }
        if !self.timing_tolerance_ratio.is_finite()
            || self.timing_tolerance_ratio <= 0.0
            || self.timing_tolerance_ratio >= 0.5
        {
            return Err(LtcDecodeError::InvalidToleranceRatio);
        }
        Ok(())
    }

    pub fn samples_per_bit(&self) -> f64 {
        (f64::from(self.sample_rate_hz)) / self.frame_rate.bit_rate_hz()
    }

    pub fn samples_per_half_bit(&self) -> f64 {
        self.samples_per_bit() * 0.5
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LtcLockState {
    Unlocked,
    Acquiring {
        consecutive_frames: u32,
    },
    Locked {
        direction: LtcPlaybackDirection,
        consecutive_frames: u32,
    },
    Holdover {
        dropped_frames: u32,
        last_direction: LtcPlaybackDirection,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct LtcDecodedFrame {
    pub timecode: LtcTimecode,
    pub direction: LtcPlaybackDirection,
    pub sample_position: usize,
    pub estimated_bit_rate_hz: f64,
    pub sync_hamming_distance: u8,
    pub parity_even: bool,
    pub raw_bits: [u8; LTC_FRAME_BITS],
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LtcDecoderDiagnostics {
    pub decoded_frames: u64,
    pub reverse_frames: u64,
    pub sync_errors: u64,
    pub phase_errors: u64,
    pub bcd_errors: u64,
    pub polarity_corrections: u64,
    pub frames_by_direction: BTreeMap<LtcPlaybackDirection, u64>,
    pub seen_hours: BTreeSet<u8>,
}

pub fn validate_drop_frame_timecode(
    hours: u8,
    minutes: u8,
    seconds: u8,
    frames: u8,
    rate: LtcFrameRate,
) -> Result<(), LtcDecodeError> {
    if hours > 23 || minutes > 59 || seconds > 59 || frames >= rate.nominal_fps() {
        return Err(LtcDecodeError::InvalidTimecodeValue);
    }
    if rate.is_drop_frame() && seconds == 0 && (minutes % 10 != 0) && frames < 2 {
        return Err(LtcDecodeError::InvalidDropFramePosition);
    }
    Ok(())
}

pub fn pack_u16_lsb_first(bits: &[u8]) -> Result<u16, LtcDecodeError> {
    if bits.len() != LTC_SYNC_WORD_BITS {
        return Err(LtcDecodeError::InvalidFrameLength);
    }
    let mut value: u16 = 0;
    for (idx, bit) in bits.iter().enumerate() {
        if (*bit & 1) != 0 {
            value |= 1u16 << idx;
        }
    }
    Ok(value)
}

pub fn detect_sync_word(
    window_bits: &[u8; LTC_SYNC_WORD_BITS],
    max_errors: u8,
) -> Option<LtcSyncMatch> {
    let word = pack_u16_lsb_first(window_bits).ok()?;
    let fwd_dist = (word ^ LTC_SYNC_FORWARD).count_ones() as u8;
    let rev_dist = (word ^ LTC_SYNC_REVERSE).count_ones() as u8;
    if fwd_dist <= rev_dist && fwd_dist <= max_errors {
        Some(LtcSyncMatch {
            direction: LtcPlaybackDirection::Forward,
            sync_word: word,
            hamming_distance: fwd_dist,
        })
    } else if rev_dist < fwd_dist && rev_dist <= max_errors {
        Some(LtcSyncMatch {
            direction: LtcPlaybackDirection::Reverse,
            sync_word: word,
            hamming_distance: rev_dist,
        })
    } else {
        None
    }
}

pub fn classify_transition_interval(
    interval_samples: f64,
    expected_bit_samples: f64,
    tolerance_ratio: f64,
) -> Result<BiphaseTransitionKind, LtcDecodeError> {
    if expected_bit_samples <= 0.0 || !expected_bit_samples.is_finite() {
        return Err(LtcDecodeError::InvalidSampleRate);
    }
    if !tolerance_ratio.is_finite() || tolerance_ratio <= 0.0 || tolerance_ratio >= 0.5 {
        return Err(LtcDecodeError::InvalidToleranceRatio);
    }
    let half_bit = expected_bit_samples * 0.5;
    let half_min = half_bit * (1.0 - tolerance_ratio);
    let half_max = half_bit * (1.0 + tolerance_ratio);
    let full_min = expected_bit_samples * (1.0 - tolerance_ratio);
    let full_max = expected_bit_samples * (1.0 + tolerance_ratio);
    if interval_samples >= half_min && interval_samples <= half_max {
        Ok(BiphaseTransitionKind::HalfBitOne)
    } else if interval_samples >= full_min && interval_samples <= full_max {
        Ok(BiphaseTransitionKind::FullBitZero)
    } else {
        Err(LtcDecodeError::PhaseTransitionOutOfRange)
    }
}

fn read_bits(bits: &[u8; LTC_FRAME_BITS], start: usize, len: usize) -> u8 {
    let mut value = 0u8;
    for offset in 0..len {
        if (bits[start + offset] & 1) != 0 {
            value |= 1u8 << offset;
        }
    }
    value
}

fn write_bits(bits: &mut [u8; LTC_FRAME_BITS], start: usize, len: usize, value: u8) {
    for offset in 0..len {
        bits[start + offset] = (value >> offset) & 1;
    }
}

fn count_ones(bits: &[u8; LTC_FRAME_BITS]) -> usize {
    bits.iter().filter(|bit| (**bit & 1) != 0).count()
}

pub fn encode_ltc_frame_bits(
    tc: &LtcTimecode,
    rate: LtcFrameRate,
) -> Result<[u8; LTC_FRAME_BITS], LtcDecodeError> {
    tc.validate(rate)?;
    let mut bits = [0u8; LTC_FRAME_BITS];
    write_bits(&mut bits, 0, 4, tc.frames % 10);
    write_bits(&mut bits, 8, 2, tc.frames / 10);
    bits[10] = u8::from(tc.drop_frame);
    bits[11] = u8::from(tc.color_frame);
    write_bits(&mut bits, 16, 4, tc.seconds % 10);
    write_bits(&mut bits, 24, 3, tc.seconds / 10);
    write_bits(&mut bits, 32, 4, tc.minutes % 10);
    write_bits(&mut bits, 40, 3, tc.minutes / 10);
    write_bits(&mut bits, 48, 4, tc.hours % 10);
    write_bits(&mut bits, 56, 2, tc.hours / 10);
    match rate {
        LtcFrameRate::Fps25 => {
            bits[43] = u8::from(tc.binary_group_flags[0]);
            bits[58] = u8::from(tc.binary_group_flags[1]);
            bits[59] = u8::from(tc.binary_group_flags[2]);
        }
        LtcFrameRate::Fps24
        | LtcFrameRate::Fps2997Drop
        | LtcFrameRate::Fps2997NonDrop
        | LtcFrameRate::Fps30 => {
            bits[27] = u8::from(tc.binary_group_flags[0]);
            bits[58] = u8::from(tc.binary_group_flags[1]);
            bits[43] = u8::from(tc.binary_group_flags[2]);
        }
    }
    let user_starts = [4, 12, 20, 28, 36, 44, 52, 60];
    for (idx, start) in user_starts.iter().enumerate() {
        write_bits(&mut bits, *start, 4, tc.user_bits[idx] & 0x0F);
    }
    for offset in 0..LTC_SYNC_WORD_BITS {
        bits[LTC_SYNC_START_BIT + offset] = ((LTC_SYNC_FORWARD >> offset) & 1) as u8;
    }
    let polarity_idx = rate.polarity_bit_index();
    bits[polarity_idx] = 0;
    if !count_ones(&bits).is_multiple_of(2) {
        bits[polarity_idx] = 1;
    }
    Ok(bits)
}

pub fn decode_ltc_frame_bits(
    bits: &[u8; LTC_FRAME_BITS],
    rate: LtcFrameRate,
    direction: LtcPlaybackDirection,
) -> Result<LtcTimecode, LtcDecodeError> {
    let mut canonical = [0u8; LTC_FRAME_BITS];
    match direction {
        LtcPlaybackDirection::Forward => canonical.copy_from_slice(bits),
        LtcPlaybackDirection::Reverse => {
            for idx in 0..LTC_FRAME_BITS {
                canonical[idx] = bits[LTC_FRAME_BITS - 1 - idx] & 1;
            }
        }
        LtcPlaybackDirection::Unknown => return Err(LtcDecodeError::InvalidSyncWord),
    }
    let mut sync_window = [0u8; LTC_SYNC_WORD_BITS];
    sync_window.copy_from_slice(&canonical[LTC_SYNC_START_BIT..LTC_FRAME_BITS]);
    let word = pack_u16_lsb_first(&sync_window)?;
    if word != LTC_SYNC_FORWARD {
        return Err(LtcDecodeError::InvalidSyncWord);
    }
    let frame_units = read_bits(&canonical, 0, 4);
    let frame_tens = read_bits(&canonical, 8, 2);
    let sec_units = read_bits(&canonical, 16, 4);
    let sec_tens = read_bits(&canonical, 24, 3);
    let min_units = read_bits(&canonical, 32, 4);
    let min_tens = read_bits(&canonical, 40, 3);
    let hour_units = read_bits(&canonical, 48, 4);
    let hour_tens = read_bits(&canonical, 56, 2);
    if frame_units > 9 || sec_units > 9 || min_units > 9 || hour_units > 9 {
        return Err(LtcDecodeError::InvalidBcdDigit);
    }
    let frames = frame_tens * 10 + frame_units;
    let seconds = sec_tens * 10 + sec_units;
    let minutes = min_tens * 10 + min_units;
    let hours = hour_tens * 10 + hour_units;
    let drop_frame = (canonical[10] & 1) != 0;
    let color_frame = (canonical[11] & 1) != 0;
    let (bgf0, bgf1, bgf2, polarity_correction) = match rate {
        LtcFrameRate::Fps25 => (
            (canonical[43] & 1) != 0,
            (canonical[58] & 1) != 0,
            (canonical[59] & 1) != 0,
            (canonical[27] & 1) != 0,
        ),
        LtcFrameRate::Fps24
        | LtcFrameRate::Fps2997Drop
        | LtcFrameRate::Fps2997NonDrop
        | LtcFrameRate::Fps30 => (
            (canonical[27] & 1) != 0,
            (canonical[58] & 1) != 0,
            (canonical[43] & 1) != 0,
            (canonical[59] & 1) != 0,
        ),
    };
    let user_starts = [4, 12, 20, 28, 36, 44, 52, 60];
    let mut user_bits = [0u8; 8];
    for (idx, start) in user_starts.iter().enumerate() {
        user_bits[idx] = read_bits(&canonical, *start, 4);
    }
    let tc = LtcTimecode {
        hours,
        minutes,
        seconds,
        frames,
        drop_frame,
        color_frame,
        binary_group_flags: [bgf0, bgf1, bgf2],
        user_bits,
        polarity_correction,
    };
    tc.validate(rate)?;
    Ok(tc)
}

pub fn modulate_biphase_mark(
    bits: &[u8],
    sample_rate_hz: u32,
    frame_rate: LtcFrameRate,
    amplitude: f32,
) -> Result<Vec<f32>, LtcDecodeError> {
    if sample_rate_hz == 0 {
        return Err(LtcDecodeError::InvalidSampleRate);
    }
    if !amplitude.is_finite() || amplitude <= 0.0 || amplitude > 1.0 {
        return Err(LtcDecodeError::InvalidAmplitude);
    }
    let samples_per_bit = f64::from(sample_rate_hz) / frame_rate.bit_rate_hz();
    let guard_samples = samples_per_bit.round().max(1.0) as usize;
    let total_samples = (bits.len() as f64 * samples_per_bit).ceil() as usize + guard_samples * 2;
    let mut out = Vec::with_capacity(total_samples);
    let mut level: f32 = -amplitude;
    for _ in 0..guard_samples {
        out.push(level);
    }
    for (bit_idx, bit) in bits.iter().enumerate() {
        let start = (bit_idx as f64 * samples_per_bit).round() as usize;
        let end = ((bit_idx + 1) as f64 * samples_per_bit).round() as usize;
        let mid = ((bit_idx as f64 + 0.5) * samples_per_bit).round() as usize;
        level = -level;
        if (*bit & 1) != 0 {
            for _ in start..mid {
                out.push(level);
            }
            level = -level;
            for _ in mid..end {
                out.push(level);
            }
        } else {
            for _ in start..end {
                out.push(level);
            }
        }
    }
    level = -level;
    for _ in 0..guard_samples {
        out.push(level);
    }
    Ok(out)
}

pub fn reverse_audio_buffer(samples: &[f32]) -> Vec<f32> {
    let mut reversed = samples.to_vec();
    reversed.reverse();
    reversed
}

pub struct LtcBiphaseDecoder {
    config: LtcDecoderConfig,
    lock_state: LtcLockState,
    diagnostics: LtcDecoderDiagnostics,
    bit_buffer: Vec<u8>,
    last_sign: i8,
    last_cross_sample: Option<usize>,
    pending_half_bit: bool,
    processed_samples: usize,
    last_sync_sample: usize,
}

impl LtcBiphaseDecoder {
    pub fn new(config: LtcDecoderConfig) -> Result<Self, LtcDecodeError> {
        config.validate()?;
        Ok(Self {
            config,
            lock_state: LtcLockState::Unlocked,
            diagnostics: LtcDecoderDiagnostics::default(),
            bit_buffer: Vec::with_capacity(LTC_FRAME_BITS * 2),
            last_sign: 0,
            last_cross_sample: None,
            pending_half_bit: false,
            processed_samples: 0,
            last_sync_sample: 0,
        })
    }

    pub fn reset(&mut self) {
        self.lock_state = LtcLockState::Unlocked;
        self.bit_buffer.clear();
        self.last_sign = 0;
        self.last_cross_sample = None;
        self.pending_half_bit = false;
        self.processed_samples = 0;
        self.last_sync_sample = 0;
    }

    pub fn config(&self) -> &LtcDecoderConfig {
        &self.config
    }

    pub fn lock_state(&self) -> LtcLockState {
        self.lock_state
    }

    pub fn diagnostics(&self) -> &LtcDecoderDiagnostics {
        &self.diagnostics
    }

    pub fn process_samples(
        &mut self,
        samples: &[f32],
    ) -> Result<Vec<LtcDecodedFrame>, LtcDecodeError> {
        if samples.is_empty() {
            return Err(LtcDecodeError::BufferTooShort);
        }
        let expected_bit_samples = self.config.samples_per_bit();
        let hysteresis = self.config.zero_cross_hysteresis;
        let mut decoded = Vec::new();
        for (idx, sample) in samples.iter().enumerate() {
            let abs_pos = self.processed_samples + idx;
            let sign = if *sample > hysteresis {
                1i8
            } else if *sample < -hysteresis {
                -1i8
            } else {
                0i8
            };
            if sign == 0 {
                continue;
            }
            if self.last_sign != 0 && sign != self.last_sign {
                if let Some(prev_pos) = self.last_cross_sample {
                    let interval = (abs_pos - prev_pos) as f64;
                    match classify_transition_interval(
                        interval,
                        expected_bit_samples,
                        self.config.timing_tolerance_ratio,
                    ) {
                        Ok(BiphaseTransitionKind::FullBitZero) => {
                            if self.pending_half_bit {
                                self.diagnostics.phase_errors += 1;
                                self.pending_half_bit = false;
                                self.on_frame_drop();
                            }
                            self.push_bit(0, abs_pos, expected_bit_samples, &mut decoded);
                        }
                        Ok(BiphaseTransitionKind::HalfBitOne) => {
                            if self.pending_half_bit {
                                self.pending_half_bit = false;
                                self.push_bit(1, abs_pos, expected_bit_samples, &mut decoded);
                            } else {
                                self.pending_half_bit = true;
                            }
                        }
                        Err(_) => {
                            self.diagnostics.phase_errors += 1;
                            self.pending_half_bit = false;
                            self.on_frame_drop();
                        }
                    }
                }
                self.last_cross_sample = Some(abs_pos);
            }
            self.last_sign = sign;
        }
        self.processed_samples += samples.len();
        Ok(decoded)
    }

    fn on_frame_drop(&mut self) {
        self.lock_state = match self.lock_state {
            LtcLockState::Locked { direction, .. } => LtcLockState::Holdover {
                dropped_frames: 1,
                last_direction: direction,
            },
            LtcLockState::Holdover {
                dropped_frames,
                last_direction,
            } => LtcLockState::Holdover {
                dropped_frames: dropped_frames.saturating_add(1),
                last_direction,
            },
            LtcLockState::Acquiring { .. } | LtcLockState::Unlocked => LtcLockState::Unlocked,
        };
    }

    fn update_lock_on_frame(&mut self, direction: LtcPlaybackDirection) {
        self.lock_state = match self.lock_state {
            LtcLockState::Unlocked => {
                if self.config.min_lock_frames <= 1 {
                    LtcLockState::Locked {
                        direction,
                        consecutive_frames: 1,
                    }
                } else {
                    LtcLockState::Acquiring {
                        consecutive_frames: 1,
                    }
                }
            }
            LtcLockState::Acquiring { consecutive_frames } => {
                let next = consecutive_frames.saturating_add(1);
                if next >= self.config.min_lock_frames {
                    LtcLockState::Locked {
                        direction,
                        consecutive_frames: next,
                    }
                } else {
                    LtcLockState::Acquiring {
                        consecutive_frames: next,
                    }
                }
            }
            LtcLockState::Locked {
                direction: prev_dir,
                consecutive_frames,
            } => {
                if prev_dir == direction {
                    LtcLockState::Locked {
                        direction,
                        consecutive_frames: consecutive_frames.saturating_add(1),
                    }
                } else {
                    LtcLockState::Acquiring {
                        consecutive_frames: 1,
                    }
                }
            }
            LtcLockState::Holdover { last_direction, .. } => {
                if last_direction == direction {
                    LtcLockState::Locked {
                        direction,
                        consecutive_frames: 1,
                    }
                } else {
                    LtcLockState::Acquiring {
                        consecutive_frames: 1,
                    }
                }
            }
        };
    }

    fn push_bit(
        &mut self,
        bit: u8,
        sample_position: usize,
        expected_bit_samples: f64,
        out: &mut Vec<LtcDecodedFrame>,
    ) {
        self.bit_buffer.push(bit & 1);
        if self.bit_buffer.len() < LTC_FRAME_BITS {
            return;
        }
        let len = self.bit_buffer.len();
        let mut tail_sync = [0u8; LTC_SYNC_WORD_BITS];
        tail_sync.copy_from_slice(&self.bit_buffer[len - LTC_SYNC_WORD_BITS..len]);
        let mut head_sync = [0u8; LTC_SYNC_WORD_BITS];
        let frame_start = len - LTC_FRAME_BITS;
        head_sync.copy_from_slice(&self.bit_buffer[frame_start..frame_start + LTC_SYNC_WORD_BITS]);

        let fwd_match = detect_sync_word(&tail_sync, self.config.max_sync_bit_errors)
            .filter(|m| m.direction == LtcPlaybackDirection::Forward);
        let rev_match = detect_sync_word(&head_sync, self.config.max_sync_bit_errors)
            .filter(|m| m.direction == LtcPlaybackDirection::Reverse);

        let Some(sync_match) = fwd_match.or(rev_match) else {
            if self.bit_buffer.len() > LTC_FRAME_BITS * 2 {
                let drain_count = self.bit_buffer.len() - LTC_FRAME_BITS;
                self.bit_buffer.drain(0..drain_count);
            }
            return;
        };
        if sync_match.direction == LtcPlaybackDirection::Reverse
            && !self.config.allow_reverse_decode
        {
            self.diagnostics.sync_errors += 1;
            return;
        }
        let mut raw_bits = [0u8; LTC_FRAME_BITS];
        raw_bits.copy_from_slice(&self.bit_buffer[frame_start..len]);
        let mut frame_for_decode = raw_bits;
        if sync_match.direction == LtcPlaybackDirection::Forward {
            for offset in 0..LTC_SYNC_WORD_BITS {
                frame_for_decode[LTC_SYNC_START_BIT + offset] =
                    ((LTC_SYNC_FORWARD >> offset) & 1) as u8;
            }
        } else {
            for offset in 0..LTC_SYNC_WORD_BITS {
                frame_for_decode[offset] = ((LTC_SYNC_REVERSE >> offset) & 1) as u8;
            }
        }
        let decode_result = decode_ltc_frame_bits(
            &frame_for_decode,
            self.config.frame_rate,
            sync_match.direction,
        );
        match decode_result {
            Ok(tc) => {
                let parity_even = count_ones(&frame_for_decode).is_multiple_of(2);
                if tc.polarity_correction {
                    self.diagnostics.polarity_corrections += 1;
                }
                let frame_span = sample_position.saturating_sub(self.last_sync_sample);
                let estimated_bit_rate_hz = if self.last_sync_sample > 0 && frame_span > 0 {
                    (LTC_FRAME_BITS as f64 * f64::from(self.config.sample_rate_hz))
                        / (frame_span as f64)
                } else {
                    f64::from(self.config.sample_rate_hz) / expected_bit_samples
                };
                self.last_sync_sample = sample_position;
                self.diagnostics.decoded_frames += 1;
                if sync_match.direction == LtcPlaybackDirection::Reverse {
                    self.diagnostics.reverse_frames += 1;
                }
                *self
                    .diagnostics
                    .frames_by_direction
                    .entry(sync_match.direction)
                    .or_insert(0) += 1;
                self.diagnostics.seen_hours.insert(tc.hours);
                self.update_lock_on_frame(sync_match.direction);
                out.push(LtcDecodedFrame {
                    timecode: tc,
                    direction: sync_match.direction,
                    sample_position,
                    estimated_bit_rate_hz,
                    sync_hamming_distance: sync_match.hamming_distance,
                    parity_even,
                    raw_bits: frame_for_decode,
                });
                self.bit_buffer.clear();
            }
            Err(LtcDecodeError::InvalidBcdDigit | LtcDecodeError::InvalidDropFramePosition) => {
                self.diagnostics.bcd_errors += 1;
                self.on_frame_drop();
            }
            Err(_) => {
                self.diagnostics.sync_errors += 1;
                self.on_frame_drop();
            }
        }
    }
}

#[cfg(test)]
mod tests;
