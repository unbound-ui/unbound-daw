use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SUBFRAME_BIT_COUNT: usize = 32;
const PREAMBLE_HALF_UI_COUNT: usize = 8;
const DATA_BIT_COUNT: usize = 28;
const DATA_HALF_UI_COUNT: usize = DATA_BIT_COUNT * 2;
const SUBFRAME_HALF_UI_COUNT: usize = PREAMBLE_HALF_UI_COUNT + DATA_HALF_UI_COUNT;
const AUX_MASK: u8 = 0x0F;
const SAMPLE_MASK: u32 = 0x000F_FFFF;
const IEC61937_SYNC_PA: u16 = 0xF872;
const IEC61937_SYNC_PB: u16 = 0x4E1F;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SubframePreamble {
    BlockStartLeft,
    Left,
    Right,
}

impl SubframePreamble {
    pub fn half_ui_pattern(self, prev_level: bool) -> [bool; PREAMBLE_HALF_UI_COUNT] {
        let base = match self {
            Self::BlockStartLeft => [true, true, true, false, true, false, false, false],
            Self::Left => [true, true, true, false, false, false, true, false],
            Self::Right => [true, true, true, false, false, true, false, false],
        };
        if prev_level {
            [
                !base[0], !base[1], !base[2], !base[3], !base[4], !base[5], !base[6], !base[7],
            ]
        } else {
            base
        }
    }

    pub fn from_half_ui_pattern(
        symbols: &[bool; PREAMBLE_HALF_UI_COUNT],
        prev_level: bool,
    ) -> Option<Self> {
        for candidate in [Self::BlockStartLeft, Self::Left, Self::Right] {
            if candidate.half_ui_pattern(prev_level) == *symbols {
                return Some(candidate);
            }
        }
        None
    }

    pub fn channel_index(self) -> u8 {
        match self {
            Self::BlockStartLeft | Self::Left => 0,
            Self::Right => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelStatusAudioMode {
    LinearPcm,
    NonLinearPcm,
}

impl ChannelStatusAudioMode {
    pub fn from_status_bit_1(bit: bool) -> Self {
        if bit {
            Self::NonLinearPcm
        } else {
            Self::LinearPcm
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValidityFlagPolicy {
    StrictMuteOnInvalid,
    HoldLastSample { max_hold_subframes: u32 },
    AllowPassthrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OutputProtectionState {
    NormalPcm,
    SoftRampingDown { remaining_steps: u32 },
    HardMuted,
    NonPcmPassthrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProtectionEventKind {
    ValidityFlagRaised,
    NonPcmStatusDetected,
    Iec61937BurstDetected,
    HoldLimitExceeded,
    SoftMuteStarted,
    HardMuteEngaged,
    PassthroughEnabled,
    RecoveryConfirmed,
    PreambleViolationObserved,
    ParityErrorObserved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpdifSpecError {
    AuxOutOfRange { value: u8 },
    SampleOutOfRange { value: u32 },
    InvalidSymbolLength { required: usize, actual: usize },
    InvalidPreamblePattern { prev_level: bool },
    MissingBoundaryTransition { bit_index: usize },
    ParityMismatch { required: bool, actual: bool },
    InvalidRampSteps { steps: u32 },
    InvalidRecoveryCount { count: u32 },
    InvalidHoldLimit { limit: u32 },
    UnknownChannel { channel: u8 },
}

impl fmt::Display for SpdifSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AuxOutOfRange { value } => {
                write!(f, "辅助位数值超出 4 位范围：{value}")
            }
            Self::SampleOutOfRange { value } => {
                write!(f, "音频采样数值超出 20 位范围：{value}")
            }
            Self::InvalidSymbolLength { required, actual } => {
                write!(f, "双相标记符号长度错误：期望 {required}，实际 {actual}")
            }
            Self::InvalidPreamblePattern { prev_level } => {
                write!(f, "前导码波形非法，前序电平为 {prev_level}")
            }
            Self::MissingBoundaryTransition { bit_index } => {
                write!(f, "双相标记解码失败：位槽 {bit_index} 缺少边界跳变")
            }
            Self::ParityMismatch { required, actual } => {
                write!(f, "偶校验失败：期望 {required}，实际 {actual}")
            }
            Self::InvalidRampSteps { steps } => {
                write!(f, "静音斜坡步数非法：{steps}")
            }
            Self::InvalidRecoveryCount { count } => {
                write!(f, "恢复确认子帧数必须大于零：{count}")
            }
            Self::InvalidHoldLimit { limit } => {
                write!(f, "保持末帧上限必须大于零：{limit}")
            }
            Self::UnknownChannel { channel } => {
                write!(f, "未知声道编号：{channel}")
            }
        }
    }
}

impl std::error::Error for SpdifSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpdifSubframe {
    pub preamble: SubframePreamble,
    pub aux_bits: u8,
    pub audio_sample: u32,
    pub validity: bool,
    pub user_bit: bool,
    pub channel_status_bit: bool,
    pub parity: bool,
}

impl SpdifSubframe {
    pub fn build(
        preamble: SubframePreamble,
        aux_bits: u8,
        audio_sample: u32,
        validity: bool,
        user_bit: bool,
        channel_status_bit: bool,
    ) -> Result<Self, SpdifSpecError> {
        if aux_bits > AUX_MASK {
            return Err(SpdifSpecError::AuxOutOfRange { value: aux_bits });
        }
        if audio_sample > SAMPLE_MASK {
            return Err(SpdifSpecError::SampleOutOfRange {
                value: audio_sample,
            });
        }
        let mut frame = Self {
            preamble,
            aux_bits,
            audio_sample,
            validity,
            user_bit,
            channel_status_bit,
            parity: false,
        };
        frame.parity = frame.compute_even_parity();
        Ok(frame)
    }

    pub fn data_word_without_parity(self) -> u32 {
        let mut word = u32::from(self.aux_bits & AUX_MASK);
        word |= (self.audio_sample & SAMPLE_MASK) << 4;
        if self.validity {
            word |= 1 << 24;
        }
        if self.user_bit {
            word |= 1 << 25;
        }
        if self.channel_status_bit {
            word |= 1 << 26;
        }
        word
    }

    pub fn compute_even_parity(self) -> bool {
        let ones = self.data_word_without_parity().count_ones();
        !ones.is_multiple_of(2)
    }

    pub fn verify_parity(self) -> Result<(), SpdifSpecError> {
        let required = self.compute_even_parity();
        if self.parity != required {
            return Err(SpdifSpecError::ParityMismatch {
                required,
                actual: self.parity,
            });
        }
        Ok(())
    }

    pub fn pack_data_bits(self) -> [bool; DATA_BIT_COUNT] {
        let mut word = self.data_word_without_parity();
        if self.parity {
            word |= 1 << 27;
        }
        let mut bits = [false; DATA_BIT_COUNT];
        for (idx, bit) in bits.iter_mut().enumerate() {
            *bit = ((word >> idx) & 1) == 1;
        }
        bits
    }

    pub fn encode_bmc(self, prev_level: bool) -> [bool; SUBFRAME_HALF_UI_COUNT] {
        let mut symbols = [false; SUBFRAME_HALF_UI_COUNT];
        let preamble = self.preamble.half_ui_pattern(prev_level);
        symbols[..PREAMBLE_HALF_UI_COUNT].copy_from_slice(&preamble);

        let mut current = preamble[PREAMBLE_HALF_UI_COUNT - 1];
        let bits = self.pack_data_bits();
        for (idx, &bit) in bits.iter().enumerate() {
            let first = !current;
            let second = if bit { !first } else { first };
            let offset = PREAMBLE_HALF_UI_COUNT + idx * 2;
            symbols[offset] = first;
            symbols[offset + 1] = second;
            current = second;
        }
        symbols
    }

    pub fn decode_bmc(symbols: &[bool], prev_level: bool) -> Result<Self, SpdifSpecError> {
        if symbols.len() != SUBFRAME_HALF_UI_COUNT {
            return Err(SpdifSpecError::InvalidSymbolLength {
                required: SUBFRAME_HALF_UI_COUNT,
                actual: symbols.len(),
            });
        }
        let mut pre_arr = [false; PREAMBLE_HALF_UI_COUNT];
        pre_arr.copy_from_slice(&symbols[..PREAMBLE_HALF_UI_COUNT]);
        let preamble = SubframePreamble::from_half_ui_pattern(&pre_arr, prev_level)
            .ok_or(SpdifSpecError::InvalidPreamblePattern { prev_level })?;

        let mut current = pre_arr[PREAMBLE_HALF_UI_COUNT - 1];
        let mut word = 0u32;
        for idx in 0..DATA_BIT_COUNT {
            let offset = PREAMBLE_HALF_UI_COUNT + idx * 2;
            let first = symbols[offset];
            let second = symbols[offset + 1];
            if first == current {
                return Err(SpdifSpecError::MissingBoundaryTransition { bit_index: idx + 4 });
            }
            if second != first {
                word |= 1 << idx;
            }
            current = second;
        }

        let aux_bits = (word & 0x0F) as u8;
        let audio_sample = (word >> 4) & SAMPLE_MASK;
        let validity = ((word >> 24) & 1) == 1;
        let user_bit = ((word >> 25) & 1) == 1;
        let channel_status_bit = ((word >> 26) & 1) == 1;
        let parity = ((word >> 27) & 1) == 1;

        let frame = Self {
            preamble,
            aux_bits,
            audio_sample,
            validity,
            user_bit,
            channel_status_bit,
            parity,
        };
        frame.verify_parity()?;
        Ok(frame)
    }

    pub fn is_iec61937_preamble_pair(first_word: u16, second_word: u16) -> bool {
        first_word == IEC61937_SYNC_PA && second_word == IEC61937_SYNC_PB
    }

    pub fn subframe_bit_count() -> usize {
        SUBFRAME_BIT_COUNT
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpdifProtectionConfig {
    pub policy: ValidityFlagPolicy,
    pub ramp_down_steps: u32,
    pub recovery_confirm_subframes: u32,
}

impl SpdifProtectionConfig {
    pub fn validate(self) -> Result<Self, SpdifSpecError> {
        if let ValidityFlagPolicy::HoldLastSample { max_hold_subframes } = self.policy
            && max_hold_subframes == 0
        {
            return Err(SpdifSpecError::InvalidHoldLimit {
                limit: max_hold_subframes,
            });
        }
        if self.recovery_confirm_subframes == 0 {
            return Err(SpdifSpecError::InvalidRecoveryCount {
                count: self.recovery_confirm_subframes,
            });
        }
        if self.ramp_down_steps > 4096 {
            return Err(SpdifSpecError::InvalidRampSteps {
                steps: self.ramp_down_steps,
            });
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChannelValidityStats {
    pub total_subframes: u64,
    pub valid_subframes: u64,
    pub invalid_subframes: u64,
    pub parity_errors: u64,
    pub preamble_errors: u64,
    pub consecutive_invalid: u32,
    pub consecutive_valid: u32,
    pub last_valid_sample: u32,
}

impl Default for ChannelValidityStats {
    fn default() -> Self {
        Self {
            total_subframes: 0,
            valid_subframes: 0,
            invalid_subframes: 0,
            parity_errors: 0,
            preamble_errors: 0,
            consecutive_invalid: 0,
            consecutive_valid: 0,
            last_valid_sample: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubframeProtectionDecision {
    pub channel: u8,
    pub state: OutputProtectionState,
    pub output_sample: u32,
    pub output_gain: f32,
    pub muted: bool,
}

#[derive(Debug, Clone)]
pub struct NonPcmMuteProtector {
    config: SpdifProtectionConfig,
    audio_mode: ChannelStatusAudioMode,
    state: OutputProtectionState,
    channel_stats: BTreeMap<u8, ChannelValidityStats>,
    events: BTreeSet<ProtectionEventKind>,
    last_pcm_word_l: u16,
    burst_detected: bool,
}

impl NonPcmMuteProtector {
    pub fn new(config: SpdifProtectionConfig) -> Result<Self, SpdifSpecError> {
        let valid = config.validate()?;
        let mut channel_stats = BTreeMap::new();
        channel_stats.insert(0, ChannelValidityStats::default());
        channel_stats.insert(1, ChannelValidityStats::default());
        Ok(Self {
            config: valid,
            audio_mode: ChannelStatusAudioMode::LinearPcm,
            state: OutputProtectionState::NormalPcm,
            channel_stats,
            events: BTreeSet::new(),
            last_pcm_word_l: 0,
            burst_detected: false,
        })
    }

    pub fn set_channel_status_audio_mode(&mut self, mode: ChannelStatusAudioMode) {
        self.audio_mode = mode;
        if mode == ChannelStatusAudioMode::NonLinearPcm {
            self.events
                .insert(ProtectionEventKind::NonPcmStatusDetected);
        }
    }

    pub fn audio_mode(&self) -> ChannelStatusAudioMode {
        self.audio_mode
    }

    pub fn state(&self) -> OutputProtectionState {
        self.state
    }

    pub fn events(&self) -> &BTreeSet<ProtectionEventKind> {
        &self.events
    }

    pub fn channel_stats(&self, channel: u8) -> Result<&ChannelValidityStats, SpdifSpecError> {
        self.channel_stats
            .get(&channel)
            .ok_or(SpdifSpecError::UnknownChannel { channel })
    }

    pub fn burst_detected(&self) -> bool {
        self.burst_detected
    }

    pub fn record_preamble_error(&mut self, channel: u8) -> Result<(), SpdifSpecError> {
        let stats = self
            .channel_stats
            .get_mut(&channel)
            .ok_or(SpdifSpecError::UnknownChannel { channel })?;
        stats.preamble_errors += 1;
        stats.consecutive_valid = 0;
        stats.consecutive_invalid += 1;
        self.events
            .insert(ProtectionEventKind::PreambleViolationObserved);
        self.engage_mute_transition();
        Ok(())
    }

    pub fn record_parity_error(&mut self, channel: u8) -> Result<(), SpdifSpecError> {
        let stats = self
            .channel_stats
            .get_mut(&channel)
            .ok_or(SpdifSpecError::UnknownChannel { channel })?;
        stats.parity_errors += 1;
        stats.consecutive_valid = 0;
        stats.consecutive_invalid += 1;
        self.events.insert(ProtectionEventKind::ParityErrorObserved);
        self.engage_mute_transition();
        Ok(())
    }

    fn engage_mute_transition(&mut self) {
        if self.config.ramp_down_steps > 1 {
            match self.state {
                OutputProtectionState::NormalPcm => {
                    self.state = OutputProtectionState::SoftRampingDown {
                        remaining_steps: self.config.ramp_down_steps - 1,
                    };
                    self.events.insert(ProtectionEventKind::SoftMuteStarted);
                }
                OutputProtectionState::SoftRampingDown { remaining_steps } => {
                    if remaining_steps <= 1 {
                        self.state = OutputProtectionState::HardMuted;
                        self.events.insert(ProtectionEventKind::HardMuteEngaged);
                    } else {
                        self.state = OutputProtectionState::SoftRampingDown {
                            remaining_steps: remaining_steps - 1,
                        };
                    }
                }
                OutputProtectionState::HardMuted => {}
                OutputProtectionState::NonPcmPassthrough => {
                    self.state = OutputProtectionState::HardMuted;
                    self.events.insert(ProtectionEventKind::HardMuteEngaged);
                }
            }
        } else {
            self.state = OutputProtectionState::HardMuted;
            self.events.insert(ProtectionEventKind::HardMuteEngaged);
        }
    }

    pub fn process_subframe(
        &mut self,
        frame: SpdifSubframe,
    ) -> Result<SubframeProtectionDecision, SpdifSpecError> {
        frame.verify_parity()?;
        let channel = frame.preamble.channel_index();
        let word16 = ((frame.audio_sample >> 4) & 0xFFFF) as u16;
        if channel == 0 {
            self.last_pcm_word_l = word16;
        } else if SpdifSubframe::is_iec61937_preamble_pair(self.last_pcm_word_l, word16) {
            self.burst_detected = true;
            self.events
                .insert(ProtectionEventKind::Iec61937BurstDetected);
        }

        let is_non_pcm_signal = frame.validity
            || self.audio_mode == ChannelStatusAudioMode::NonLinearPcm
            || self.burst_detected;

        if frame.validity {
            self.events.insert(ProtectionEventKind::ValidityFlagRaised);
        }

        let (last_valid_sample, consecutive_invalid, consecutive_valid) = {
            let stats = self
                .channel_stats
                .get_mut(&channel)
                .ok_or(SpdifSpecError::UnknownChannel { channel })?;
            stats.total_subframes += 1;
            if is_non_pcm_signal {
                stats.invalid_subframes += 1;
                stats.consecutive_invalid += 1;
                stats.consecutive_valid = 0;
            } else {
                stats.valid_subframes += 1;
                stats.consecutive_valid += 1;
                stats.consecutive_invalid = 0;
                stats.last_valid_sample = frame.audio_sample;
            }
            (
                stats.last_valid_sample,
                stats.consecutive_invalid,
                stats.consecutive_valid,
            )
        };

        if is_non_pcm_signal {
            match self.config.policy {
                ValidityFlagPolicy::AllowPassthrough => {
                    self.state = OutputProtectionState::NonPcmPassthrough;
                    self.events.insert(ProtectionEventKind::PassthroughEnabled);
                    Ok(SubframeProtectionDecision {
                        channel,
                        state: self.state,
                        output_sample: frame.audio_sample,
                        output_gain: 1.0,
                        muted: false,
                    })
                }
                ValidityFlagPolicy::HoldLastSample { max_hold_subframes } => {
                    if consecutive_invalid <= max_hold_subframes {
                        Ok(SubframeProtectionDecision {
                            channel,
                            state: self.state,
                            output_sample: last_valid_sample,
                            output_gain: 1.0,
                            muted: false,
                        })
                    } else {
                        self.events.insert(ProtectionEventKind::HoldLimitExceeded);
                        self.engage_mute_transition();
                        let gain = self.current_gain();
                        Ok(SubframeProtectionDecision {
                            channel,
                            state: self.state,
                            output_sample: if gain > 0.0 { last_valid_sample } else { 0 },
                            output_gain: gain,
                            muted: self.state == OutputProtectionState::HardMuted,
                        })
                    }
                }
                ValidityFlagPolicy::StrictMuteOnInvalid => {
                    self.engage_mute_transition();
                    let gain = self.current_gain();
                    Ok(SubframeProtectionDecision {
                        channel,
                        state: self.state,
                        output_sample: 0,
                        output_gain: gain,
                        muted: self.state == OutputProtectionState::HardMuted,
                    })
                }
            }
        } else {
            if self.state != OutputProtectionState::NormalPcm
                && consecutive_valid >= self.config.recovery_confirm_subframes
            {
                self.state = OutputProtectionState::NormalPcm;
                self.burst_detected = false;
                self.events.insert(ProtectionEventKind::RecoveryConfirmed);
            }
            let gain = self.current_gain();
            let muted = self.state == OutputProtectionState::HardMuted;
            let output_sample = if muted { 0 } else { frame.audio_sample };
            Ok(SubframeProtectionDecision {
                channel,
                state: self.state,
                output_sample,
                output_gain: gain,
                muted,
            })
        }
    }

    fn current_gain(&self) -> f32 {
        match self.state {
            OutputProtectionState::NormalPcm | OutputProtectionState::NonPcmPassthrough => 1.0,
            OutputProtectionState::SoftRampingDown { remaining_steps } => {
                if self.config.ramp_down_steps == 0 {
                    0.0
                } else {
                    remaining_steps as f32 / self.config.ramp_down_steps as f32
                }
            }
            OutputProtectionState::HardMuted => 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpdifStreamReport {
    pub decoded_subframes: usize,
    pub muted_subframes: usize,
    pub passthrough_subframes: usize,
    pub final_state: OutputProtectionState,
    pub events: BTreeSet<ProtectionEventKind>,
}

pub fn audit_bmc_stream(
    encoded_subframes: &[[bool; SUBFRAME_HALF_UI_COUNT]],
    initial_level: bool,
    config: SpdifProtectionConfig,
) -> Result<SpdifStreamReport, SpdifSpecError> {
    let mut protector = NonPcmMuteProtector::new(config)?;
    let mut prev_level = initial_level;
    let mut decoded_subframes = 0usize;
    let mut muted_subframes = 0usize;
    let mut passthrough_subframes = 0usize;

    for symbols in encoded_subframes {
        let frame = SpdifSubframe::decode_bmc(symbols, prev_level)?;
        prev_level = symbols[SUBFRAME_HALF_UI_COUNT - 1];
        decoded_subframes += 1;
        let decision = protector.process_subframe(frame)?;
        if decision.muted {
            muted_subframes += 1;
        }
        if decision.state == OutputProtectionState::NonPcmPassthrough {
            passthrough_subframes += 1;
        }
    }

    Ok(SpdifStreamReport {
        decoded_subframes,
        muted_subframes,
        passthrough_subframes,
        final_state: protector.state(),
        events: protector.events().clone(),
    })
}

#[cfg(test)]
mod tests;
