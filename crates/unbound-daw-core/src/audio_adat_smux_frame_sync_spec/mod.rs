use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const ADAT_PHYSICAL_CHANNELS: usize = 8;
const ADAT_FRAME_BITS: usize = 256;
const ADAT_FRAME_BYTES: usize = 32;
const ADAT_SYNC_ZERO_BITS: usize = 10;
const ADAT_USER_BITS_START: usize = 11;
const ADAT_USER_BITS_LEN: usize = 4;
const ADAT_AUDIO_BITS_START: usize = 16;
const ADAT_CHANNEL_BITS: usize = 30;
const ADAT_NIBBLE_BITS: usize = 4;
const ADAT_NIBBLES_PER_CHANNEL: usize = 6;
const ADAT_SAMPLE_MIN: i32 = -8_388_608;
const ADAT_SAMPLE_MAX: i32 = 8_388_607;
const ADAT_SAMPLE_MASK: u32 = 0x00FF_FFFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdatSampleRate {
    Rate44100,
    Rate48000,
    Rate88200,
    Rate96000,
    Rate176400,
    Rate192000,
}

impl AdatSampleRate {
    pub fn hz(self) -> u32 {
        match self {
            Self::Rate44100 => 44_100,
            Self::Rate48000 => 48_000,
            Self::Rate88200 => 88_200,
            Self::Rate96000 => 96_000,
            Self::Rate176400 => 176_400,
            Self::Rate192000 => 192_000,
        }
    }

    pub fn from_hz(hz: u32) -> Result<Self, AdatSpecError> {
        match hz {
            44_100 => Ok(Self::Rate44100),
            48_000 => Ok(Self::Rate48000),
            88_200 => Ok(Self::Rate88200),
            96_000 => Ok(Self::Rate96000),
            176_400 => Ok(Self::Rate176400),
            192_000 => Ok(Self::Rate192000),
            _ => Err(AdatSpecError::UnsupportedSampleRate { hz }),
        }
    }

    pub fn expected_mode(self) -> SmuxMode {
        match self {
            Self::Rate44100 | Self::Rate48000 => SmuxMode::Base1x,
            Self::Rate88200 | Self::Rate96000 => SmuxMode::Smux2,
            Self::Rate176400 | Self::Rate192000 => SmuxMode::Smux4,
        }
    }

    pub fn clock_family(self) -> ClockFamily {
        match self {
            Self::Rate44100 | Self::Rate88200 | Self::Rate176400 => ClockFamily::Family44k,
            Self::Rate48000 | Self::Rate96000 | Self::Rate192000 => ClockFamily::Family48k,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClockFamily {
    Family44k,
    Family48k,
}

impl ClockFamily {
    pub fn label(self) -> &'static str {
        match self {
            Self::Family44k => "44.1kHz 时钟族",
            Self::Family48k => "48kHz 时钟族",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmuxMode {
    Base1x,
    Smux2,
    Smux4,
}

impl SmuxMode {
    pub fn fold_factor(self) -> usize {
        match self {
            Self::Base1x => 1,
            Self::Smux2 => 2,
            Self::Smux4 => 4,
        }
    }

    pub fn logical_channel_count(self) -> usize {
        ADAT_PHYSICAL_CHANNELS / self.fold_factor()
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Base1x => "ADAT-1x (8 通道)",
            Self::Smux2 => "S/MUX-2 (4 通道)",
            Self::Smux4 => "S/MUX-4 (2 通道)",
        }
    }

    pub fn validate_rate(self, rate: AdatSampleRate) -> Result<(), AdatSpecError> {
        let expected = rate.expected_mode();
        if expected != self {
            return Err(AdatSpecError::SampleRateModeMismatch {
                rate_hz: rate.hz(),
                mode: self,
                expected_mode: expected,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdatSpecError {
    UnsupportedSampleRate {
        hz: u32,
    },
    SampleRateModeMismatch {
        rate_hz: u32,
        mode: SmuxMode,
        expected_mode: SmuxMode,
    },
    ClockFamilySwitchRejected {
        from_hz: u32,
        to_hz: u32,
    },
    PhysicalChannelOutOfBounds {
        channel: usize,
        max_exclusive: usize,
    },
    LogicalChannelOutOfBounds {
        channel: usize,
        max_exclusive: usize,
        mode: SmuxMode,
    },
    LogicalInputCountMismatch {
        expected: usize,
        actual: usize,
        mode: SmuxMode,
    },
    SampleValueOutOfRange {
        channel: usize,
        value: i32,
    },
    InvalidSyncHeader {
        first_nonzero_bit: usize,
    },
    InvalidDelimiterBit {
        bit_index: usize,
    },
    FrameSlipDetected {
        offset_bits: usize,
    },
    InvalidPolicyThreshold {
        field: &'static str,
    },
}

impl fmt::Display for AdatSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSampleRate { hz } => {
                write!(f, "不支持的 ADAT 采样率：{} Hz", hz)
            }
            Self::SampleRateModeMismatch {
                rate_hz,
                mode,
                expected_mode,
            } => {
                write!(
                    f,
                    "采样率 {} Hz 与模式 {} 不匹配，应使用 {}",
                    rate_hz,
                    mode.label(),
                    expected_mode.label()
                )
            }
            Self::ClockFamilySwitchRejected { from_hz, to_hz } => {
                write!(f, "拒绝跨时钟族切换：{} Hz -> {} Hz", from_hz, to_hz)
            }
            Self::PhysicalChannelOutOfBounds {
                channel,
                max_exclusive,
            } => {
                write!(
                    f,
                    "物理通道索引越界：{}（有效范围 0..{}）",
                    channel, max_exclusive
                )
            }
            Self::LogicalChannelOutOfBounds {
                channel,
                max_exclusive,
                mode,
            } => {
                write!(
                    f,
                    "逻辑通道索引越界：{}（模式 {} 有效范围 0..{}）",
                    channel,
                    mode.label(),
                    max_exclusive
                )
            }
            Self::LogicalInputCountMismatch {
                expected,
                actual,
                mode,
            } => {
                write!(
                    f,
                    "模式 {} 逻辑通道输入数量不匹配：期望 {}，实际 {}",
                    mode.label(),
                    expected,
                    actual
                )
            }
            Self::SampleValueOutOfRange { channel, value } => {
                write!(
                    f,
                    "通道 {} 的采样值 {} 超出 24-bit 有符号范围 [{}..={}]",
                    channel, value, ADAT_SAMPLE_MIN, ADAT_SAMPLE_MAX
                )
            }
            Self::InvalidSyncHeader { first_nonzero_bit } => {
                write!(f, "同步头无效：第 {} 位出现非零比特", first_nonzero_bit)
            }
            Self::InvalidDelimiterBit { bit_index } => {
                write!(f, "帧定界位无效：第 {} 位必须为 1", bit_index)
            }
            Self::FrameSlipDetected { offset_bits } => {
                write!(f, "检测到帧滑移：同步头偏移 {} 位", offset_bits)
            }
            Self::InvalidPolicyThreshold { field } => {
                write!(f, "同步策略阈值无效：{} 必须大于 0", field)
            }
        }
    }
}

impl std::error::Error for AdatSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelMapping {
    pub logical_channel: usize,
    pub sample_offset: usize,
    pub physical_channel: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct UserBits {
    pub timecode_active: bool,
    pub midi_data_active: bool,
    pub word_clock_locked: bool,
    pub varispeed_active: bool,
}

impl UserBits {
    pub fn to_raw_nibble(self) -> u8 {
        let mut raw = 0u8;
        if self.timecode_active {
            raw |= 0b0001;
        }
        if self.midi_data_active {
            raw |= 0b0010;
        }
        if self.word_clock_locked {
            raw |= 0b0100;
        }
        if self.varispeed_active {
            raw |= 0b1000;
        }
        raw
    }

    pub fn from_raw_nibble(raw: u8) -> Self {
        Self {
            timecode_active: (raw & 0b0001) != 0,
            midi_data_active: (raw & 0b0010) != 0,
            word_clock_locked: (raw & 0b0100) != 0,
            varispeed_active: (raw & 0b1000) != 0,
        }
    }

    pub fn active_flags(self) -> BTreeSet<String> {
        let mut flags = BTreeSet::new();
        if self.timecode_active {
            flags.insert("时间码有效".to_string());
        }
        if self.midi_data_active {
            flags.insert("MIDI控制位有效".to_string());
        }
        if self.word_clock_locked {
            flags.insert("字时钟已锁定".to_string());
        }
        if self.varispeed_active {
            flags.insert("变速模式激活".to_string());
        }
        flags
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdatPhysicalFrame {
    pub user_bits: UserBits,
    pub samples: [i32; ADAT_PHYSICAL_CHANNELS],
}

impl AdatPhysicalFrame {
    pub fn new(
        user_bits: UserBits,
        samples: [i32; ADAT_PHYSICAL_CHANNELS],
    ) -> Result<Self, AdatSpecError> {
        for (ch, &val) in samples.iter().enumerate() {
            if !(ADAT_SAMPLE_MIN..=ADAT_SAMPLE_MAX).contains(&val) {
                return Err(AdatSpecError::SampleValueOutOfRange {
                    channel: ch,
                    value: val,
                });
            }
        }
        Ok(Self { user_bits, samples })
    }

    pub fn encode_raw_bits(&self) -> [u8; ADAT_FRAME_BYTES] {
        let mut bits = [0u8; ADAT_FRAME_BYTES];
        set_bit(&mut bits, ADAT_SYNC_ZERO_BITS, true);

        let raw_user = self.user_bits.to_raw_nibble();
        for idx in 0..ADAT_USER_BITS_LEN {
            let bit_val = ((raw_user >> idx) & 1) != 0;
            set_bit(&mut bits, ADAT_USER_BITS_START + idx, bit_val);
        }
        set_bit(&mut bits, ADAT_USER_BITS_START + ADAT_USER_BITS_LEN, true);

        for (ch, &sample) in self.samples.iter().enumerate() {
            let ch_base = ADAT_AUDIO_BITS_START + ch * ADAT_CHANNEL_BITS;
            let unsigned_24 = (sample as u32) & ADAT_SAMPLE_MASK;
            for nibble_idx in 0..ADAT_NIBBLES_PER_CHANNEL {
                let nibble_base = ch_base + nibble_idx * (ADAT_NIBBLE_BITS + 1);
                let shift = (ADAT_NIBBLES_PER_CHANNEL - 1 - nibble_idx) * ADAT_NIBBLE_BITS;
                let nibble = (unsigned_24 >> shift) & 0x0F;
                for b in 0..ADAT_NIBBLE_BITS {
                    let is_one = ((nibble >> (ADAT_NIBBLE_BITS - 1 - b)) & 1) != 0;
                    set_bit(&mut bits, nibble_base + b, is_one);
                }
                set_bit(&mut bits, nibble_base + ADAT_NIBBLE_BITS, true);
            }
        }

        bits
    }

    pub fn decode_raw_bits(bits: &[u8; ADAT_FRAME_BYTES]) -> Result<Self, AdatSpecError> {
        for idx in 0..ADAT_SYNC_ZERO_BITS {
            if get_bit(bits, idx) {
                return Err(AdatSpecError::InvalidSyncHeader {
                    first_nonzero_bit: idx,
                });
            }
        }
        if !get_bit(bits, ADAT_SYNC_ZERO_BITS) {
            return Err(AdatSpecError::InvalidDelimiterBit {
                bit_index: ADAT_SYNC_ZERO_BITS,
            });
        }

        let mut raw_user = 0u8;
        for idx in 0..ADAT_USER_BITS_LEN {
            if get_bit(bits, ADAT_USER_BITS_START + idx) {
                raw_user |= 1u8 << idx;
            }
        }
        let user_delim = ADAT_USER_BITS_START + ADAT_USER_BITS_LEN;
        if !get_bit(bits, user_delim) {
            return Err(AdatSpecError::InvalidDelimiterBit {
                bit_index: user_delim,
            });
        }

        let mut samples = [0i32; ADAT_PHYSICAL_CHANNELS];
        for (ch, sample_slot) in samples.iter_mut().enumerate() {
            let ch_base = ADAT_AUDIO_BITS_START + ch * ADAT_CHANNEL_BITS;
            let mut unsigned_24 = 0u32;
            for nibble_idx in 0..ADAT_NIBBLES_PER_CHANNEL {
                let nibble_base = ch_base + nibble_idx * (ADAT_NIBBLE_BITS + 1);
                for b in 0..ADAT_NIBBLE_BITS {
                    unsigned_24 <<= 1;
                    if get_bit(bits, nibble_base + b) {
                        unsigned_24 |= 1;
                    }
                }
                let delim_idx = nibble_base + ADAT_NIBBLE_BITS;
                if !get_bit(bits, delim_idx) {
                    return Err(AdatSpecError::InvalidDelimiterBit {
                        bit_index: delim_idx,
                    });
                }
            }
            *sample_slot = sign_extend_24(unsigned_24);
        }

        Ok(Self {
            user_bits: UserBits::from_raw_nibble(raw_user),
            samples,
        })
    }
}

pub fn frame_bit_count() -> usize {
    ADAT_FRAME_BITS
}

pub fn physical_channel_count() -> usize {
    ADAT_PHYSICAL_CHANNELS
}

pub fn map_logical_to_physical(
    mode: SmuxMode,
    logical_channel: usize,
) -> Result<Vec<usize>, AdatSpecError> {
    let max_logical = mode.logical_channel_count();
    if logical_channel >= max_logical {
        return Err(AdatSpecError::LogicalChannelOutOfBounds {
            channel: logical_channel,
            max_exclusive: max_logical,
            mode,
        });
    }
    let factor = mode.fold_factor();
    let start = logical_channel * factor;
    Ok((start..(start + factor)).collect())
}

pub fn map_physical_to_logical(
    mode: SmuxMode,
    physical_channel: usize,
) -> Result<ChannelMapping, AdatSpecError> {
    if physical_channel >= ADAT_PHYSICAL_CHANNELS {
        return Err(AdatSpecError::PhysicalChannelOutOfBounds {
            channel: physical_channel,
            max_exclusive: ADAT_PHYSICAL_CHANNELS,
        });
    }
    let factor = mode.fold_factor();
    Ok(ChannelMapping {
        logical_channel: physical_channel / factor,
        sample_offset: physical_channel % factor,
        physical_channel,
    })
}

pub fn fold_logical_samples(
    mode: SmuxMode,
    user_bits: UserBits,
    logical_bundles: &[Vec<i32>],
) -> Result<AdatPhysicalFrame, AdatSpecError> {
    let expected_logical = mode.logical_channel_count();
    if logical_bundles.len() != expected_logical {
        return Err(AdatSpecError::LogicalInputCountMismatch {
            expected: expected_logical,
            actual: logical_bundles.len(),
            mode,
        });
    }

    let factor = mode.fold_factor();
    let mut physical = [0i32; ADAT_PHYSICAL_CHANNELS];
    for (log_ch, bundle) in logical_bundles.iter().enumerate() {
        if bundle.len() != factor {
            return Err(AdatSpecError::LogicalInputCountMismatch {
                expected: factor,
                actual: bundle.len(),
                mode,
            });
        }
        for (offset, &sample) in bundle.iter().enumerate() {
            let phys_ch = log_ch * factor + offset;
            if !(ADAT_SAMPLE_MIN..=ADAT_SAMPLE_MAX).contains(&sample) {
                return Err(AdatSpecError::SampleValueOutOfRange {
                    channel: phys_ch,
                    value: sample,
                });
            }
            physical[phys_ch] = sample;
        }
    }

    AdatPhysicalFrame::new(user_bits, physical)
}

pub fn unfold_physical_frame(mode: SmuxMode, frame: &AdatPhysicalFrame) -> Vec<Vec<i32>> {
    let factor = mode.fold_factor();
    let logical_count = mode.logical_channel_count();
    let mut result = Vec::with_capacity(logical_count);
    for log_ch in 0..logical_count {
        let start = log_ch * factor;
        result.push(frame.samples[start..(start + factor)].to_vec());
    }
    result
}

pub fn validate_rate_transition(
    current_rate: AdatSampleRate,
    current_mode: SmuxMode,
    next_rate: AdatSampleRate,
    next_mode: SmuxMode,
    allow_clock_family_change: bool,
) -> Result<(), AdatSpecError> {
    current_mode.validate_rate(current_rate)?;
    next_mode.validate_rate(next_rate)?;
    if !allow_clock_family_change && current_rate.clock_family() != next_rate.clock_family() {
        return Err(AdatSpecError::ClockFamilySwitchRejected {
            from_hz: current_rate.hz(),
            to_hz: next_rate.hz(),
        });
    }
    Ok(())
}

pub fn encode_nrzi(
    raw_bits: &[u8; ADAT_FRAME_BYTES],
    initial_level: bool,
) -> ([u8; ADAT_FRAME_BYTES], bool) {
    let mut encoded = [0u8; ADAT_FRAME_BYTES];
    let mut level = initial_level;
    for idx in 0..ADAT_FRAME_BITS {
        if get_bit(raw_bits, idx) {
            level = !level;
        }
        set_bit(&mut encoded, idx, level);
    }
    (encoded, level)
}

pub fn decode_nrzi(
    encoded_bits: &[u8; ADAT_FRAME_BYTES],
    initial_level: bool,
) -> ([u8; ADAT_FRAME_BYTES], bool) {
    let mut decoded = [0u8; ADAT_FRAME_BYTES];
    let mut prev_level = initial_level;
    for idx in 0..ADAT_FRAME_BITS {
        let curr_level = get_bit(encoded_bits, idx);
        set_bit(&mut decoded, idx, curr_level != prev_level);
        prev_level = curr_level;
    }
    (decoded, prev_level)
}

pub fn find_sync_offset(raw_bits: &[u8; ADAT_FRAME_BYTES]) -> Option<usize> {
    for start in 0..ADAT_FRAME_BITS {
        let mut ok = true;
        for delta in 0..ADAT_SYNC_ZERO_BITS {
            let bit_idx = (start + delta) % ADAT_FRAME_BITS;
            if get_bit(raw_bits, bit_idx) {
                ok = false;
                break;
            }
        }
        if ok && get_bit(raw_bits, (start + ADAT_SYNC_ZERO_BITS) % ADAT_FRAME_BITS) {
            return Some(start);
        }
    }
    None
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SyncState {
    Unlocked,
    Acquiring,
    Locked,
    SyncLoss,
    Recovering,
}

impl SyncState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获同步中",
            Self::Locked => "已锁定",
            Self::SyncLoss => "同步丢失",
            Self::Recovering => "恢复同步中",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SyncPolicy {
    pub lock_threshold: u32,
    pub loss_threshold: u32,
    pub recover_threshold: u32,
    pub max_allowed_slip_bits: usize,
}

impl Default for SyncPolicy {
    fn default() -> Self {
        Self {
            lock_threshold: 3,
            loss_threshold: 2,
            recover_threshold: 2,
            max_allowed_slip_bits: 4,
        }
    }
}

impl SyncPolicy {
    pub fn validate(self) -> Result<(), AdatSpecError> {
        if self.lock_threshold == 0 {
            return Err(AdatSpecError::InvalidPolicyThreshold {
                field: "lock_threshold",
            });
        }
        if self.loss_threshold == 0 {
            return Err(AdatSpecError::InvalidPolicyThreshold {
                field: "loss_threshold",
            });
        }
        if self.recover_threshold == 0 {
            return Err(AdatSpecError::InvalidPolicyThreshold {
                field: "recover_threshold",
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SyncRecoveryMachine {
    policy: SyncPolicy,
    state: SyncState,
    sample_rate: AdatSampleRate,
    mode: SmuxMode,
    consecutive_valid: u32,
    consecutive_invalid: u32,
    total_frames: u64,
    valid_frames: u64,
    loss_events: u64,
    slip_events: u64,
    last_sync_offset: Option<usize>,
    last_user_bits: UserBits,
    last_error: Option<String>,
}

impl SyncRecoveryMachine {
    pub fn new(
        sample_rate: AdatSampleRate,
        mode: SmuxMode,
        policy: SyncPolicy,
    ) -> Result<Self, AdatSpecError> {
        mode.validate_rate(sample_rate)?;
        policy.validate()?;
        Ok(Self {
            policy,
            state: SyncState::Unlocked,
            sample_rate,
            mode,
            consecutive_valid: 0,
            consecutive_invalid: 0,
            total_frames: 0,
            valid_frames: 0,
            loss_events: 0,
            slip_events: 0,
            last_sync_offset: None,
            last_user_bits: UserBits::default(),
            last_error: None,
        })
    }

    pub fn state(&self) -> SyncState {
        self.state
    }

    pub fn sample_rate(&self) -> AdatSampleRate {
        self.sample_rate
    }

    pub fn mode(&self) -> SmuxMode {
        self.mode
    }

    pub fn switch_rate(
        &mut self,
        next_rate: AdatSampleRate,
        next_mode: SmuxMode,
        allow_clock_family_change: bool,
    ) -> Result<(), AdatSpecError> {
        validate_rate_transition(
            self.sample_rate,
            self.mode,
            next_rate,
            next_mode,
            allow_clock_family_change,
        )?;
        self.sample_rate = next_rate;
        self.mode = next_mode;
        self.state = SyncState::Acquiring;
        self.consecutive_valid = 0;
        self.consecutive_invalid = 0;
        self.last_error = None;
        Ok(())
    }

    pub fn ingest_raw_frame(
        &mut self,
        raw_bits: &[u8; ADAT_FRAME_BYTES],
    ) -> Result<AdatPhysicalFrame, AdatSpecError> {
        self.total_frames += 1;
        let sync_offset = find_sync_offset(raw_bits);
        self.last_sync_offset = sync_offset;

        match sync_offset {
            Some(0) => match AdatPhysicalFrame::decode_raw_bits(raw_bits) {
                Ok(frame) => {
                    self.valid_frames += 1;
                    self.consecutive_valid += 1;
                    self.consecutive_invalid = 0;
                    self.last_user_bits = frame.user_bits;
                    self.last_error = None;
                    self.advance_on_valid();
                    Ok(frame)
                }
                Err(err) => {
                    self.record_invalid(err);
                    Err(err)
                }
            },
            Some(offset) => {
                self.slip_events += 1;
                let err = AdatSpecError::FrameSlipDetected {
                    offset_bits: offset,
                };
                self.record_invalid(err);
                Err(err)
            }
            None => {
                let err = AdatSpecError::InvalidSyncHeader {
                    first_nonzero_bit: 0,
                };
                self.record_invalid(err);
                Err(err)
            }
        }
    }

    pub fn ingest_nrzi_frame(
        &mut self,
        encoded_bits: &[u8; ADAT_FRAME_BYTES],
        initial_level: bool,
    ) -> (Result<AdatPhysicalFrame, AdatSpecError>, bool) {
        let (decoded, end_level) = decode_nrzi(encoded_bits, initial_level);
        (self.ingest_raw_frame(&decoded), end_level)
    }

    fn advance_on_valid(&mut self) {
        self.state = match self.state {
            SyncState::Unlocked => {
                if self.consecutive_valid >= self.policy.lock_threshold {
                    SyncState::Locked
                } else {
                    SyncState::Acquiring
                }
            }
            SyncState::Acquiring => {
                if self.consecutive_valid >= self.policy.lock_threshold {
                    SyncState::Locked
                } else {
                    SyncState::Acquiring
                }
            }
            SyncState::Locked => SyncState::Locked,
            SyncState::SyncLoss => {
                if self.consecutive_valid >= self.policy.recover_threshold {
                    SyncState::Locked
                } else {
                    SyncState::Recovering
                }
            }
            SyncState::Recovering => {
                if self.consecutive_valid >= self.policy.recover_threshold {
                    SyncState::Locked
                } else {
                    SyncState::Recovering
                }
            }
        };
    }

    fn record_invalid(&mut self, err: AdatSpecError) {
        self.consecutive_valid = 0;
        self.consecutive_invalid += 1;
        self.last_error = Some(err.to_string());
        self.state = match self.state {
            SyncState::Locked => {
                if self.consecutive_invalid >= self.policy.loss_threshold {
                    self.loss_events += 1;
                    SyncState::SyncLoss
                } else {
                    SyncState::Locked
                }
            }
            SyncState::Acquiring | SyncState::Recovering => {
                if self.consecutive_invalid >= self.policy.loss_threshold {
                    self.loss_events += 1;
                    SyncState::SyncLoss
                } else {
                    self.state
                }
            }
            SyncState::SyncLoss => SyncState::SyncLoss,
            SyncState::Unlocked => SyncState::Unlocked,
        };
    }

    pub fn snapshot(&self) -> AdatSyncSnapshot {
        let mut metrics = BTreeMap::new();
        metrics.insert(
            "sample_rate_hz".to_string(),
            self.sample_rate.hz().to_string(),
        );
        metrics.insert(
            "logical_channels".to_string(),
            self.mode.logical_channel_count().to_string(),
        );
        metrics.insert(
            "fold_factor".to_string(),
            self.mode.fold_factor().to_string(),
        );
        metrics.insert("total_frames".to_string(), self.total_frames.to_string());
        metrics.insert("valid_frames".to_string(), self.valid_frames.to_string());
        metrics.insert("loss_events".to_string(), self.loss_events.to_string());
        metrics.insert("slip_events".to_string(), self.slip_events.to_string());
        metrics.insert(
            "consecutive_valid".to_string(),
            self.consecutive_valid.to_string(),
        );
        metrics.insert(
            "consecutive_invalid".to_string(),
            self.consecutive_invalid.to_string(),
        );
        metrics.insert(
            "user_bits_raw".to_string(),
            format!("0x{:X}", self.last_user_bits.to_raw_nibble()),
        );
        if let Some(offset) = self.last_sync_offset {
            metrics.insert("last_sync_offset".to_string(), offset.to_string());
        }

        let mut flags = self.last_user_bits.active_flags();
        if self.state == SyncState::Locked {
            flags.insert("帧同步稳定".to_string());
        }
        if self.slip_events > 0 {
            flags.insert("存在历史滑移".to_string());
        }
        if self.loss_events > 0 {
            flags.insert("存在历史失锁".to_string());
        }

        AdatSyncSnapshot {
            state_label: self.state.label().to_string(),
            mode_label: self.mode.label().to_string(),
            clock_family_label: self.sample_rate.clock_family().label().to_string(),
            metrics,
            active_flags: flags,
            last_error: self.last_error.clone(),
        }
    }

    pub fn diagnostic_report(&self) -> DiagnosticReport {
        let mut entries = Vec::new();
        entries.push(DiagnosticEntry {
            code: "SYNC_STATE".to_string(),
            severity: match self.state {
                SyncState::Locked => DiagnosticSeverity::Info,
                SyncState::Acquiring | SyncState::Recovering => DiagnosticSeverity::Warning,
                SyncState::Unlocked | SyncState::SyncLoss => DiagnosticSeverity::Error,
            },
            message: format!(
                "当前同步状态：{}（{}，{} Hz，{}）",
                self.state.label(),
                self.mode.label(),
                self.sample_rate.hz(),
                self.sample_rate.clock_family().label()
            ),
        });

        if self.slip_events > 0 {
            entries.push(DiagnosticEntry {
                code: "FRAME_SLIP".to_string(),
                severity: DiagnosticSeverity::Warning,
                message: format!("累计检测到 {} 次帧滑移事件", self.slip_events),
            });
        }

        if self.loss_events > 0 {
            entries.push(DiagnosticEntry {
                code: "SYNC_LOSS".to_string(),
                severity: DiagnosticSeverity::Error,
                message: format!("累计触发 {} 次同步丢失事件", self.loss_events),
            });
        }

        if let Some(offset) = self.last_sync_offset {
            if offset > self.policy.max_allowed_slip_bits {
                entries.push(DiagnosticEntry {
                    code: "SLIP_OVER_LIMIT".to_string(),
                    severity: DiagnosticSeverity::Error,
                    message: format!(
                        "最近同步头偏移 {} 位超过容限 {} 位",
                        offset, self.policy.max_allowed_slip_bits
                    ),
                });
            }
        }

        if !self.last_user_bits.word_clock_locked {
            entries.push(DiagnosticEntry {
                code: "WORD_CLOCK_UNLOCKED".to_string(),
                severity: DiagnosticSeverity::Warning,
                message: "User Bits 字时钟状态位未置位".to_string(),
            });
        }

        if let Some(ref err_msg) = self.last_error {
            entries.push(DiagnosticEntry {
                code: "LAST_ERROR".to_string(),
                severity: DiagnosticSeverity::Error,
                message: format!("最近错误：{}", err_msg),
            });
        }

        DiagnosticReport {
            snapshot: self.snapshot(),
            entries,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AdatSyncSnapshot {
    pub state_label: String,
    pub mode_label: String,
    pub clock_family_label: String,
    pub metrics: BTreeMap<String, String>,
    pub active_flags: BTreeSet<String>,
    pub last_error: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticEntry {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiagnosticReport {
    pub snapshot: AdatSyncSnapshot,
    pub entries: Vec<DiagnosticEntry>,
}

impl DiagnosticReport {
    pub fn has_error(&self) -> bool {
        self.entries
            .iter()
            .any(|e| e.severity == DiagnosticSeverity::Error)
    }

    pub fn render_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "ADAT 诊断报告 | 状态={} | 模式={} | 时钟族={}",
            self.snapshot.state_label, self.snapshot.mode_label, self.snapshot.clock_family_label
        ));
        for entry in &self.entries {
            lines.push(format!(
                "[{}][{}] {}",
                entry.severity.label(),
                entry.code,
                entry.message
            ));
        }
        lines.join("\n")
    }
}

fn get_bit(bytes: &[u8; ADAT_FRAME_BYTES], bit_index: usize) -> bool {
    let byte_idx = bit_index / 8;
    let bit_in_byte = 7 - (bit_index % 8);
    ((bytes[byte_idx] >> bit_in_byte) & 1) != 0
}

fn set_bit(bytes: &mut [u8; ADAT_FRAME_BYTES], bit_index: usize, value: bool) {
    let byte_idx = bit_index / 8;
    let bit_in_byte = 7 - (bit_index % 8);
    if value {
        bytes[byte_idx] |= 1u8 << bit_in_byte;
    } else {
        bytes[byte_idx] &= !(1u8 << bit_in_byte);
    }
}

fn sign_extend_24(value: u32) -> i32 {
    let masked = value & ADAT_SAMPLE_MASK;
    if (masked & 0x0080_0000) != 0 {
        (masked | 0xFF00_0000) as i32
    } else {
        masked as i32
    }
}

#[cfg(test)]
mod tests;
