use serde::{Deserialize, Serialize};

use crate::film_cue_audio_dsp::error::FilmCueAudioError;

pub const LTC_BITS_PER_FRAME: usize = 80;
pub const LTC_HALF_BITS_PER_FRAME: u128 = 160;
pub const LTC_SYNC_WORD: u16 = 0xBFFC;

const DROP_FRAME_TEN_MIN_FRAMES: u64 = 17_982;
const DROP_FRAME_ONE_MIN_FRAMES: u64 = 1_798;
const DROP_FRAME_24H_FRAMES: u64 = 2_589_408;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LtcFrameRate {
    Fps24,
    Fps25,
    Fps29_97Drop,
    Fps30,
}

impl LtcFrameRate {
    pub const ALL: [Self; 4] = [Self::Fps24, Self::Fps25, Self::Fps29_97Drop, Self::Fps30];

    pub const fn fps_numerator(self) -> u64 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97Drop => 30_000,
            Self::Fps30 => 30,
        }
    }

    pub const fn fps_denominator(self) -> u64 {
        match self {
            Self::Fps24 | Self::Fps25 | Self::Fps30 => 1,
            Self::Fps29_97Drop => 1_001,
        }
    }

    pub const fn nominal_fps(self) -> u8 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps29_97Drop | Self::Fps30 => 30,
        }
    }

    pub const fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97Drop)
    }

    pub fn fps_f64(self) -> f64 {
        (self.fps_numerator() as f64) / (self.fps_denominator() as f64)
    }

    pub const fn frames_per_24h(self) -> u64 {
        match self {
            Self::Fps24 => 24 * 86_400,
            Self::Fps25 => 25 * 86_400,
            Self::Fps29_97Drop => DROP_FRAME_24H_FRAMES,
            Self::Fps30 => 30 * 86_400,
        }
    }

    pub const fn timecode_from_frame_index(self, frame_index: u64) -> LtcTimecode {
        let wrapped = frame_index % self.frames_per_24h();
        match self {
            Self::Fps29_97Drop => {
                let d = wrapped / DROP_FRAME_TEN_MIN_FRAMES;
                let m = wrapped % DROP_FRAME_TEN_MIN_FRAMES;
                let extra_mins = if m >= 2 {
                    (m - 2) / DROP_FRAME_ONE_MIN_FRAMES
                } else {
                    0
                };
                let adj = wrapped + 18 * d + 2 * extra_mins;
                let frames = (adj % 30) as u8;
                let total_secs = adj / 30;
                let seconds = (total_secs % 60) as u8;
                let total_mins = total_secs / 60;
                let minutes = (total_mins % 60) as u8;
                let hours = ((total_mins / 60) % 24) as u8;
                LtcTimecode {
                    hours,
                    minutes,
                    seconds,
                    frames,
                    drop_frame: true,
                    color_frame: false,
                }
            }
            Self::Fps24 | Self::Fps25 | Self::Fps30 => {
                let n = self.nominal_fps() as u64;
                let frames = (wrapped % n) as u8;
                let total_secs = wrapped / n;
                let seconds = (total_secs % 60) as u8;
                let total_mins = total_secs / 60;
                let minutes = (total_mins % 60) as u8;
                let hours = ((total_mins / 60) % 24) as u8;
                LtcTimecode {
                    hours,
                    minutes,
                    seconds,
                    frames,
                    drop_frame: false,
                    color_frame: false,
                }
            }
        }
    }

    pub fn frame_index_from_timecode(self, tc: LtcTimecode) -> Result<u64, FilmCueAudioError> {
        let nominal = self.nominal_fps();
        if tc.hours >= 24 || tc.minutes >= 60 || tc.seconds >= 60 || tc.frames >= nominal {
            return Err(FilmCueAudioError::InvalidTimecode {
                hours: tc.hours,
                minutes: tc.minutes,
                seconds: tc.seconds,
                frames: tc.frames,
                rate: self,
            });
        }
        if self.is_drop_frame()
            && tc.seconds == 0
            && !tc.minutes.is_multiple_of(10)
            && tc.frames < 2
        {
            return Err(FilmCueAudioError::InvalidTimecode {
                hours: tc.hours,
                minutes: tc.minutes,
                seconds: tc.seconds,
                frames: tc.frames,
                rate: self,
            });
        }
        let total_minutes = u64::from(tc.hours) * 60 + u64::from(tc.minutes);
        let nominal_u64 = u64::from(nominal);
        let raw_frames =
            ((total_minutes * 60) + u64::from(tc.seconds)) * nominal_u64 + u64::from(tc.frames);
        if self.is_drop_frame() {
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            Ok(raw_frames.saturating_sub(dropped))
        } else {
            Ok(raw_frames)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LtcTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
    pub color_frame: bool,
}

impl LtcTimecode {
    pub const ZERO_NDF: Self = Self {
        hours: 0,
        minutes: 0,
        seconds: 0,
        frames: 0,
        drop_frame: false,
        color_frame: false,
    };
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct LtcFrameBits {
    low: u64,
    high: u16,
}

impl LtcFrameBits {
    pub const ZERO: Self = Self { low: 0, high: 0 };

    pub const fn from_raw(low: u64, high: u16) -> Self {
        Self { low, high }
    }

    pub const fn low_bits(self) -> u64 {
        self.low
    }

    pub const fn sync_word(self) -> u16 {
        self.high
    }

    pub const fn has_valid_sync_word(self) -> bool {
        self.high == LTC_SYNC_WORD
    }

    pub const fn bit(self, index: usize) -> bool {
        if index < 64 {
            ((self.low >> index) & 1) != 0
        } else if index < LTC_BITS_PER_FRAME {
            ((self.high >> (index - 64)) & 1) != 0
        } else {
            false
        }
    }

    pub fn set_bit(&mut self, index: usize, value: bool) {
        if index < 64 {
            let mask = 1_u64 << index;
            if value {
                self.low |= mask;
            } else {
                self.low &= !mask;
            }
        } else if index < LTC_BITS_PER_FRAME {
            let mask = 1_u16 << (index - 64);
            if value {
                self.high |= mask;
            } else {
                self.high &= !mask;
            }
        }
    }

    pub const fn ones_count(self) -> u32 {
        self.low.count_ones() + self.high.count_ones()
    }

    pub const fn ones_before(self, bit_index: usize) -> u32 {
        if bit_index == 0 {
            0
        } else if bit_index < 64 {
            let mask = (1_u64 << bit_index) - 1;
            (self.low & mask).count_ones()
        } else if bit_index < LTC_BITS_PER_FRAME {
            let high_mask = (1_u16 << (bit_index - 64)) - 1;
            self.low.count_ones() + (self.high & high_mask).count_ones()
        } else {
            self.ones_count()
        }
    }

    pub fn encode_timecode(
        tc: LtcTimecode,
        rate: LtcFrameRate,
        user_bits: [u8; 8],
    ) -> Result<Self, FilmCueAudioError> {
        let _ = rate.frame_index_from_timecode(tc)?;
        let mut frame = Self::ZERO;

        write_bcd(&mut frame, 0, tc.frames % 10, 4);
        write_bcd(&mut frame, 4, user_bits[0], 4);
        write_bcd(&mut frame, 8, tc.frames / 10, 2);
        frame.set_bit(10, rate.is_drop_frame() || tc.drop_frame);
        frame.set_bit(11, tc.color_frame);
        write_bcd(&mut frame, 12, user_bits[1], 4);

        write_bcd(&mut frame, 16, tc.seconds % 10, 4);
        write_bcd(&mut frame, 20, user_bits[2], 4);
        write_bcd(&mut frame, 24, tc.seconds / 10, 3);
        write_bcd(&mut frame, 28, user_bits[3], 4);

        write_bcd(&mut frame, 32, tc.minutes % 10, 4);
        write_bcd(&mut frame, 36, user_bits[4], 4);
        write_bcd(&mut frame, 40, tc.minutes / 10, 3);
        write_bcd(&mut frame, 44, user_bits[5], 4);

        write_bcd(&mut frame, 48, tc.hours % 10, 4);
        write_bcd(&mut frame, 52, user_bits[6], 4);
        write_bcd(&mut frame, 56, tc.hours / 10, 2);
        write_bcd(&mut frame, 60, user_bits[7], 4);

        frame.high = LTC_SYNC_WORD;

        let parity_bit = match rate {
            LtcFrameRate::Fps25 => 59,
            LtcFrameRate::Fps24 | LtcFrameRate::Fps29_97Drop | LtcFrameRate::Fps30 => 27,
        };
        frame.set_bit(parity_bit, false);
        if frame.ones_count() % 2 != 0 {
            frame.set_bit(parity_bit, true);
        }

        Ok(frame)
    }

    pub fn decode_timecode(self) -> LtcTimecode {
        let frames = read_bcd(self, 0, 4) + 10 * read_bcd(self, 8, 2);
        let seconds = read_bcd(self, 16, 4) + 10 * read_bcd(self, 24, 3);
        let minutes = read_bcd(self, 32, 4) + 10 * read_bcd(self, 40, 3);
        let hours = read_bcd(self, 48, 4) + 10 * read_bcd(self, 56, 2);
        LtcTimecode {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: self.bit(10),
            color_frame: self.bit(11),
        }
    }

    pub fn decode_user_bits(self) -> [u8; 8] {
        [
            read_bcd(self, 4, 4),
            read_bcd(self, 12, 4),
            read_bcd(self, 20, 4),
            read_bcd(self, 28, 4),
            read_bcd(self, 36, 4),
            read_bcd(self, 44, 4),
            read_bcd(self, 52, 4),
            read_bcd(self, 60, 4),
        ]
    }

    pub const fn polarity_at_half_bit(self, half_bit_in_frame: usize) -> f32 {
        let bit_index = half_bit_in_frame / 2;
        let is_second_half = (half_bit_in_frame & 1) == 1;
        let boundary_toggles = (bit_index as u32) + 1;
        let prior_mid_toggles = self.ones_before(bit_index);
        let current_mid_toggle = if is_second_half && self.bit(bit_index) {
            1
        } else {
            0
        };
        let total_toggles = boundary_toggles + prior_mid_toggles + current_mid_toggle;
        if total_toggles % 2 == 1 {
            1.0_f32
        } else {
            -1.0_f32
        }
    }

    pub const fn hamming_distance(self, other: Self) -> u32 {
        (self.low ^ other.low).count_ones() + (self.high ^ other.high).count_ones()
    }
}

fn write_bcd(frame: &mut LtcFrameBits, start_bit: usize, value: u8, width: usize) {
    for bit_offset in 0..width {
        let is_set = ((value >> bit_offset) & 1) != 0;
        frame.set_bit(start_bit + bit_offset, is_set);
    }
}

const fn read_bcd(frame: LtcFrameBits, start_bit: usize, width: usize) -> u8 {
    let mut value = 0_u8;
    let mut bit_offset = 0;
    while bit_offset < width {
        if frame.bit(start_bit + bit_offset) {
            value |= 1_u8 << bit_offset;
        }
        bit_offset += 1;
    }
    value
}

pub fn encode_ltc_frame_bi_phase(bits: LtcFrameBits, amplitude: f32, out: &mut [f32]) {
    let len = out.len();
    if len == 0 {
        return;
    }
    let amp = if amplitude.is_finite() {
        amplitude.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let len_u128 = len as u128;
    for (idx, slot) in out.iter_mut().enumerate() {
        let half_bit = ((idx as u128) * LTC_HALF_BITS_PER_FRAME / len_u128) as usize;
        let clamped_half = half_bit.min(159);
        *slot = bits.polarity_at_half_bit(clamped_half) * amp;
    }
}

pub fn evaluate_ltc_sample_at(
    sample_index: u64,
    sample_rate_hz: f64,
    rate: LtcFrameRate,
    start_frame: u64,
    amplitude: f32,
) -> (f32, u64, LtcTimecode) {
    let sr_scaled = (sample_rate_hz * 1_000.0).round().max(1.0) as u128;
    let num = u128::from(rate.fps_numerator()) * LTC_HALF_BITS_PER_FRAME * 1_000;
    let den = sr_scaled * u128::from(rate.fps_denominator());
    let total_half_bits = (u128::from(sample_index) * num) / den;
    let frame_offset = (total_half_bits / LTC_HALF_BITS_PER_FRAME) as u64;
    let half_bit_in_frame = (total_half_bits % LTC_HALF_BITS_PER_FRAME) as usize;
    let abs_frame = start_frame.wrapping_add(frame_offset);
    let tc = rate.timecode_from_frame_index(abs_frame);
    let bits = LtcFrameBits::encode_timecode(tc, rate, [0; 8]).unwrap_or(LtcFrameBits::ZERO);
    let sample = bits.polarity_at_half_bit(half_bit_in_frame) * amplitude;
    (sample, abs_frame, tc)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LtcDecodedFrame {
    pub bits: LtcFrameBits,
    pub timecode: LtcTimecode,
    pub sample_position: u64,
}

#[derive(Debug, Clone, Copy)]
pub struct LtcStreamDecoder {
    expected_bit_samples: f64,
    tracked_bit_samples: f64,
    min_bit_samples: f64,
    max_bit_samples: f64,
    hysteresis: f32,
    initialized: bool,
    last_sign: i8,
    samples_since_edge: u64,
    sample_cursor: u64,
    half_bit_pending: bool,
    first_half_len: f64,
    shift_low: u64,
    shift_high: u16,
    bits_received: u64,
    bits_since_sync: u64,
    decoded_frames: u64,
}

impl LtcStreamDecoder {
    pub fn new(sample_rate_hz: f64, rate: LtcFrameRate) -> Result<Self, FilmCueAudioError> {
        if !sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&sample_rate_hz) {
            return Err(FilmCueAudioError::InvalidSampleRate);
        }
        let bit_rate = rate.fps_f64() * (LTC_BITS_PER_FRAME as f64);
        let expected_bit_samples = sample_rate_hz / bit_rate;
        Ok(Self {
            expected_bit_samples,
            tracked_bit_samples: expected_bit_samples,
            min_bit_samples: expected_bit_samples * 0.65,
            max_bit_samples: expected_bit_samples * 1.35,
            hysteresis: 1e-4,
            initialized: false,
            last_sign: 0,
            samples_since_edge: 0,
            sample_cursor: 0,
            half_bit_pending: false,
            first_half_len: 0.0,
            shift_low: 0,
            shift_high: 0,
            bits_received: 0,
            bits_since_sync: 0,
            decoded_frames: 0,
        })
    }

    pub fn reset(&mut self) {
        self.tracked_bit_samples = self.expected_bit_samples;
        self.initialized = false;
        self.last_sign = 0;
        self.samples_since_edge = 0;
        self.sample_cursor = 0;
        self.half_bit_pending = false;
        self.first_half_len = 0.0;
        self.shift_low = 0;
        self.shift_high = 0;
        self.bits_received = 0;
        self.bits_since_sync = 0;
        self.decoded_frames = 0;
    }

    pub const fn decoded_frame_count(&self) -> u64 {
        self.decoded_frames
    }

    pub fn push_sample(&mut self, sample: f32) -> Option<LtcDecodedFrame> {
        let s = if sample.is_finite() { sample } else { 0.0 };
        let current_sign = if s > self.hysteresis {
            1_i8
        } else if s < -self.hysteresis {
            -1_i8
        } else {
            self.last_sign
        };

        let mut emitted = None;
        if !self.initialized {
            if current_sign != 0 {
                self.initialized = true;
                self.last_sign = current_sign;
                self.samples_since_edge = 1;
            }
        } else if current_sign != 0 && current_sign != self.last_sign {
            let interval = self.samples_since_edge as f64;
            self.last_sign = current_sign;
            self.samples_since_edge = 1;
            emitted = self.on_transition(interval);
        } else {
            self.samples_since_edge = self.samples_since_edge.saturating_add(1);
        }

        self.sample_cursor = self.sample_cursor.saturating_add(1);
        emitted
    }

    pub fn flush(&mut self) -> Option<LtcDecodedFrame> {
        if !self.initialized || self.samples_since_edge == 0 {
            return None;
        }
        let interval = self.samples_since_edge as f64;
        let threshold = self.tracked_bit_samples * 0.75;
        if self.half_bit_pending && interval >= self.tracked_bit_samples * 0.35 {
            self.half_bit_pending = false;
            self.samples_since_edge = 0;
            return self.push_decoded_bit(true);
        }
        if !self.half_bit_pending && interval >= threshold {
            self.samples_since_edge = 0;
            return self.push_decoded_bit(false);
        }
        None
    }

    pub fn decode_slice_into(&mut self, samples: &[f32], out: &mut [LtcDecodedFrame]) -> usize {
        let mut written = 0_usize;
        for &sample in samples {
            if let Some(frame) = self.push_sample(sample)
                && written < out.len()
            {
                out[written] = frame;
                written += 1;
            }
        }
        written
    }

    fn on_transition(&mut self, interval: f64) -> Option<LtcDecodedFrame> {
        let threshold = self.tracked_bit_samples * 0.75;
        if interval <= threshold {
            if self.half_bit_pending {
                let full_bit = self.first_half_len + interval;
                self.update_bit_period(full_bit);
                self.half_bit_pending = false;
                self.push_decoded_bit(true)
            } else {
                self.half_bit_pending = true;
                self.first_half_len = interval;
                None
            }
        } else {
            self.half_bit_pending = false;
            self.update_bit_period(interval);
            self.push_decoded_bit(false)
        }
    }

    fn update_bit_period(&mut self, measured: f64) {
        if measured >= self.min_bit_samples && measured <= self.max_bit_samples {
            self.tracked_bit_samples = self.tracked_bit_samples * 0.92 + measured * 0.08;
        }
    }

    fn push_decoded_bit(&mut self, bit: bool) -> Option<LtcDecodedFrame> {
        let carry = u64::from(self.shift_high & 1);
        self.shift_low = (self.shift_low >> 1) | (carry << 63);
        self.shift_high = (self.shift_high >> 1) | (u16::from(bit) << 15);
        self.bits_received = self.bits_received.saturating_add(1);
        self.bits_since_sync = self.bits_since_sync.saturating_add(1);

        if self.bits_received >= LTC_BITS_PER_FRAME as u64
            && self.shift_high == LTC_SYNC_WORD
            && (self.decoded_frames == 0 || self.bits_since_sync >= LTC_BITS_PER_FRAME as u64)
        {
            self.bits_since_sync = 0;
            self.decoded_frames = self.decoded_frames.saturating_add(1);
            let bits = LtcFrameBits::from_raw(self.shift_low, self.shift_high);
            return Some(LtcDecodedFrame {
                bits,
                timecode: bits.decode_timecode(),
                sample_position: self.sample_cursor,
            });
        }
        None
    }
}
