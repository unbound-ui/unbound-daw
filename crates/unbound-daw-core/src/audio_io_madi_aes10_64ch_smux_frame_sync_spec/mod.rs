use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MadiSpecError {
    InvalidChannelIndex {
        index: u16,
        limit: u16,
    },
    InvalidSubframeSlot {
        slot: u16,
        limit: u16,
    },
    InvalidSampleRate {
        rate_hz: u32,
    },
    VarispeedOutOfRange {
        ratio_ppm: i64,
        min_ppm: i64,
        max_ppm: i64,
    },
    InvalidNibble {
        nibble: u8,
    },
    InvalidConfig {
        detail: String,
    },
    MissingLinkTelemetry {
        link: MadiPhysicalLink,
    },
    NoHealthyLinkAvailable,
}

impl fmt::Display for MadiSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelIndex { index, limit } => {
                write!(
                    f,
                    "逻辑通道索引越界：当前 {index}，允许上限 {limit}（不含）"
                )
            }
            Self::InvalidSubframeSlot { slot, limit } => {
                write!(f, "子帧槽位越界：当前 {slot}，允许上限 {limit}（不含）")
            }
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "不支持的 MADI 采样率：{rate_hz} Hz")
            }
            Self::VarispeedOutOfRange {
                ratio_ppm,
                min_ppm,
                max_ppm,
            } => {
                write!(
                    f,
                    "Varispeed 变速比例超出允许范围：{ratio_ppm} ppm（允许 {min_ppm}..={max_ppm} ppm）"
                )
            }
            Self::InvalidNibble { nibble } => {
                write!(f, "无效的 4 位数据半字节：{nibble}（允许 0..=15）")
            }
            Self::InvalidConfig { detail } => {
                write!(f, "MADI 规范配置无效：{detail}")
            }
            Self::MissingLinkTelemetry { link } => {
                write!(f, "缺少物理链路遥测数据：{}", link.label_zh())
            }
            Self::NoHealthyLinkAvailable => {
                write!(f, "光纤与 BNC 同轴双链路均不可用，无法完成冗余仲裁")
            }
        }
    }
}

impl Error for MadiSpecError {}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiFrameFormat {
    Ch56,
    Ch64,
}

impl MadiFrameFormat {
    pub fn total_subframes(self) -> u16 {
        match self {
            Self::Ch56 => 56,
            Self::Ch64 => 64,
        }
    }

    pub fn bits_per_subframe(self) -> u32 {
        32
    }

    pub fn payload_bits_per_frame(self) -> u32 {
        u32::from(self.total_subframes()) * self.bits_per_subframe()
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Ch56 => "56 通道帧（AES10-1991 兼容）",
            Self::Ch64 => "64 通道帧（AES10-2003 扩展）",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiSmuxMode {
    Normal1x,
    Smux2,
    Smux4,
}

impl MadiSmuxMode {
    pub fn factor(self) -> u16 {
        match self {
            Self::Normal1x => 1,
            Self::Smux2 => 2,
            Self::Smux4 => 4,
        }
    }

    pub fn effective_channels(self, format: MadiFrameFormat) -> u16 {
        format.total_subframes() / self.factor()
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal1x => "1x 标准帧（无折叠）",
            Self::Smux2 => "S/MUX2（双倍速 2 槽折叠）",
            Self::Smux4 => "S/MUX4（四倍速 4 槽折叠）",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiBaseSampleRate {
    Rate44100,
    Rate48000,
}

impl MadiBaseSampleRate {
    pub fn hz(self) -> u32 {
        match self {
            Self::Rate44100 => 44_100,
            Self::Rate48000 => 48_000,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MadiSampleRateSpec {
    pub base: MadiBaseSampleRate,
    pub smux: MadiSmuxMode,
}

impl MadiSampleRateSpec {
    pub fn from_hz(rate_hz: u32) -> Result<Self, MadiSpecError> {
        match rate_hz {
            44_100 => Ok(Self {
                base: MadiBaseSampleRate::Rate44100,
                smux: MadiSmuxMode::Normal1x,
            }),
            48_000 => Ok(Self {
                base: MadiBaseSampleRate::Rate48000,
                smux: MadiSmuxMode::Normal1x,
            }),
            88_200 => Ok(Self {
                base: MadiBaseSampleRate::Rate44100,
                smux: MadiSmuxMode::Smux2,
            }),
            96_000 => Ok(Self {
                base: MadiBaseSampleRate::Rate48000,
                smux: MadiSmuxMode::Smux2,
            }),
            176_400 => Ok(Self {
                base: MadiBaseSampleRate::Rate44100,
                smux: MadiSmuxMode::Smux4,
            }),
            192_000 => Ok(Self {
                base: MadiBaseSampleRate::Rate48000,
                smux: MadiSmuxMode::Smux4,
            }),
            _ => Err(MadiSpecError::InvalidSampleRate { rate_hz }),
        }
    }

    pub fn effective_hz(self) -> u32 {
        self.base.hz() * u32::from(self.smux.factor())
    }

    pub fn frame_rate_hz(self) -> u32 {
        self.base.hz()
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiPhysicalLink {
    Optical,
    Coax,
}

impl MadiPhysicalLink {
    pub fn other(self) -> Self {
        match self {
            Self::Optical => Self::Coax,
            Self::Coax => Self::Optical,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Optical => "光纤（Optical）",
            Self::Coax => "BNC 同轴（Coax）",
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiSyncState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiSymbol4b5b {
    Data(u8),
    SyncJ,
    SyncK,
    Quiet,
    Idle,
    Invalid(u8),
}

impl MadiSymbol4b5b {
    pub fn encode_4b(nibble: u8) -> Result<u8, MadiSpecError> {
        let code = match nibble {
            0x0 => 0b11110,
            0x1 => 0b01001,
            0x2 => 0b10100,
            0x3 => 0b10101,
            0x4 => 0b01010,
            0x5 => 0b01011,
            0x6 => 0b01110,
            0x7 => 0b01111,
            0x8 => 0b10010,
            0x9 => 0b10011,
            0xA => 0b10110,
            0xB => 0b10111,
            0xC => 0b11010,
            0xD => 0b11011,
            0xE => 0b11100,
            0xF => 0b11101,
            _ => return Err(MadiSpecError::InvalidNibble { nibble }),
        };
        Ok(code)
    }

    pub fn decode_5b(code: u8) -> Self {
        match code & 0b11111 {
            0b11110 => Self::Data(0x0),
            0b01001 => Self::Data(0x1),
            0b10100 => Self::Data(0x2),
            0b10101 => Self::Data(0x3),
            0b01010 => Self::Data(0x4),
            0b01011 => Self::Data(0x5),
            0b01110 => Self::Data(0x6),
            0b01111 => Self::Data(0x7),
            0b10010 => Self::Data(0x8),
            0b10011 => Self::Data(0x9),
            0b10110 => Self::Data(0xA),
            0b10111 => Self::Data(0xB),
            0b11010 => Self::Data(0xC),
            0b11011 => Self::Data(0xD),
            0b11100 => Self::Data(0xE),
            0b11101 => Self::Data(0xF),
            0b11000 => Self::SyncJ,
            0b10001 => Self::SyncK,
            0b00000 => Self::Quiet,
            0b11111 => Self::Idle,
            other => Self::Invalid(other),
        }
    }

    pub fn is_valid(self) -> bool {
        !matches!(self, Self::Invalid(_))
    }

    pub fn is_sync_code(self) -> bool {
        matches!(self, Self::SyncJ | Self::SyncK)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadiChannelMapping {
    pub logical_channel: u16,
    pub subframes: Vec<u16>,
    pub smux: MadiSmuxMode,
    pub format: MadiFrameFormat,
}

pub fn map_logical_to_subframes(
    format: MadiFrameFormat,
    smux: MadiSmuxMode,
    logical_channel: u16,
) -> Result<MadiChannelMapping, MadiSpecError> {
    let limit = smux.effective_channels(format);
    if logical_channel >= limit {
        return Err(MadiSpecError::InvalidChannelIndex {
            index: logical_channel,
            limit,
        });
    }
    let factor = smux.factor();
    let start = logical_channel * factor;
    let subframes = (0..factor).map(|offset| start + offset).collect();
    Ok(MadiChannelMapping {
        logical_channel,
        subframes,
        smux,
        format,
    })
}

pub fn map_subframe_to_logical(
    format: MadiFrameFormat,
    smux: MadiSmuxMode,
    subframe: u16,
) -> Result<(u16, u8), MadiSpecError> {
    let limit = format.total_subframes();
    if subframe >= limit {
        return Err(MadiSpecError::InvalidSubframeSlot {
            slot: subframe,
            limit,
        });
    }
    let factor = smux.factor();
    let logical = subframe / factor;
    let phase = (subframe % factor) as u8;
    Ok((logical, phase))
}

pub fn build_channel_fold_table(
    format: MadiFrameFormat,
    smux: MadiSmuxMode,
) -> BTreeMap<u16, Vec<u16>> {
    let count = smux.effective_channels(format);
    let mut table = BTreeMap::new();
    for ch in 0..count {
        if let Ok(mapping) = map_logical_to_subframes(format, smux, ch) {
            table.insert(ch, mapping.subframes);
        }
    }
    table
}

pub fn verify_fold_table_bijection(
    format: MadiFrameFormat,
    smux: MadiSmuxMode,
) -> Result<(), MadiSpecError> {
    let table = build_channel_fold_table(format, smux);
    let expected_channels = usize::from(smux.effective_channels(format));
    if table.len() != expected_channels {
        return Err(MadiSpecError::InvalidConfig {
            detail: format!(
                "折叠表逻辑通道数量不匹配：实际 {}，预期 {}",
                table.len(),
                expected_channels
            ),
        });
    }
    let mut seen = BTreeSet::new();
    for (&logical, slots) in &table {
        if slots.len() != usize::from(smux.factor()) {
            return Err(MadiSpecError::InvalidConfig {
                detail: format!("逻辑通道 {logical} 的折叠子帧数量异常"),
            });
        }
        for (expected_phase, &slot) in slots.iter().enumerate() {
            if !seen.insert(slot) {
                return Err(MadiSpecError::InvalidConfig {
                    detail: format!("子帧槽位 {slot} 被重复映射"),
                });
            }
            let (mapped_logical, mapped_phase) = map_subframe_to_logical(format, smux, slot)?;
            if mapped_logical != logical || usize::from(mapped_phase) != expected_phase {
                return Err(MadiSpecError::InvalidConfig {
                    detail: format!("子帧槽位 {slot} 反向映射校验失败"),
                });
            }
        }
    }
    let total_slots = usize::from(format.total_subframes());
    if seen.len() != total_slots {
        return Err(MadiSpecError::InvalidConfig {
            detail: format!(
                "子帧槽位覆盖不完整：实际 {}，预期 {}",
                seen.len(),
                total_slots
            ),
        });
    }
    Ok(())
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MadiSubframeWord {
    pub channel_zero: bool,
    pub active_audio: bool,
    pub audio_bit_mode: u8,
    pub audio_sample_24: u32,
    pub validity: bool,
    pub user_bit: bool,
    pub channel_status: bool,
}

impl MadiSubframeWord {
    pub fn pack(self) -> u32 {
        let mut word = 0u32;
        if self.channel_zero {
            word |= 1 << 0;
        }
        if self.active_audio {
            word |= 1 << 1;
        }
        word |= (u32::from(self.audio_bit_mode) & 0b11) << 2;
        word |= (self.audio_sample_24 & 0x00FF_FFFF) << 4;
        if self.validity {
            word |= 1 << 28;
        }
        if self.user_bit {
            word |= 1 << 29;
        }
        if self.channel_status {
            word |= 1 << 30;
        }
        if (word & 0x7FFF_FFFF).count_ones() % 2 == 1 {
            word |= 1 << 31;
        }
        word
    }

    pub fn unpack(word: u32) -> Self {
        Self {
            channel_zero: (word & (1 << 0)) != 0,
            active_audio: (word & (1 << 1)) != 0,
            audio_bit_mode: ((word >> 2) & 0b11) as u8,
            audio_sample_24: (word >> 4) & 0x00FF_FFFF,
            validity: (word & (1 << 28)) != 0,
            user_bit: (word & (1 << 29)) != 0,
            channel_status: (word & (1 << 30)) != 0,
        }
    }

    pub fn check_even_parity(word: u32) -> bool {
        word.count_ones() % 2 == 0
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MadiSyncPolicy {
    pub lock_acquire_frames: u32,
    pub loss_of_lock_threshold: u32,
    pub max_invalid_symbols_per_window: u32,
    pub window_frames: u64,
}

impl Default for MadiSyncPolicy {
    fn default() -> Self {
        Self {
            lock_acquire_frames: 4,
            loss_of_lock_threshold: 3,
            max_invalid_symbols_per_window: 2,
            window_frames: 64,
        }
    }
}

impl MadiSyncPolicy {
    pub fn validate(self) -> Result<(), MadiSpecError> {
        if self.lock_acquire_frames == 0 {
            return Err(MadiSpecError::InvalidConfig {
                detail: "同步锁定所需连续帧数必须大于 0".to_string(),
            });
        }
        if self.loss_of_lock_threshold == 0 {
            return Err(MadiSpecError::InvalidConfig {
                detail: "失锁判定阈值必须大于 0".to_string(),
            });
        }
        if self.window_frames == 0 {
            return Err(MadiSpecError::InvalidConfig {
                detail: "同步统计窗口帧数必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MadiSyncSnapshot {
    pub state: MadiSyncState,
    pub total_frames: u64,
    pub total_sync_losses: u64,
    pub total_invalid_symbols: u64,
    pub consecutive_valid_syncs: u32,
    pub consecutive_missed_syncs: u32,
    pub invalid_symbols_in_window: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadiSyncMonitor {
    policy: MadiSyncPolicy,
    state: MadiSyncState,
    total_frames: u64,
    total_sync_losses: u64,
    total_invalid_symbols: u64,
    consecutive_valid_syncs: u32,
    consecutive_missed_syncs: u32,
    invalid_symbols_in_window: u32,
    window_frame_progress: u64,
}

impl MadiSyncMonitor {
    pub fn new(policy: MadiSyncPolicy) -> Result<Self, MadiSpecError> {
        policy.validate()?;
        Ok(Self {
            policy,
            state: MadiSyncState::Unlocked,
            total_frames: 0,
            total_sync_losses: 0,
            total_invalid_symbols: 0,
            consecutive_valid_syncs: 0,
            consecutive_missed_syncs: 0,
            invalid_symbols_in_window: 0,
            window_frame_progress: 0,
        })
    }

    pub fn observe_symbol_pair(&mut self, first_5b: u8, second_5b: u8) -> MadiSyncState {
        let s0 = MadiSymbol4b5b::decode_5b(first_5b);
        let s1 = MadiSymbol4b5b::decode_5b(second_5b);
        let sync_ok = s0 == MadiSymbol4b5b::SyncJ && s1 == MadiSymbol4b5b::SyncK;
        let mut invalid = 0u32;
        if !s0.is_valid() {
            invalid += 1;
        }
        if !s1.is_valid() {
            invalid += 1;
        }
        self.observe_frame_sync(sync_ok, invalid)
    }

    pub fn observe_frame_sync(&mut self, sync_ok: bool, invalid_symbols: u32) -> MadiSyncState {
        self.total_frames += 1;
        self.total_invalid_symbols += u64::from(invalid_symbols);
        self.invalid_symbols_in_window = self
            .invalid_symbols_in_window
            .saturating_add(invalid_symbols);
        self.window_frame_progress += 1;
        if self.window_frame_progress >= self.policy.window_frames {
            self.window_frame_progress = 0;
            self.invalid_symbols_in_window = invalid_symbols;
        }

        let symbol_budget_exceeded =
            self.invalid_symbols_in_window > self.policy.max_invalid_symbols_per_window;

        if sync_ok && !symbol_budget_exceeded {
            self.consecutive_missed_syncs = 0;
            self.consecutive_valid_syncs = self.consecutive_valid_syncs.saturating_add(1);
            match self.state {
                MadiSyncState::Unlocked | MadiSyncState::Acquiring => {
                    if self.consecutive_valid_syncs >= self.policy.lock_acquire_frames {
                        self.state = MadiSyncState::Locked;
                    } else {
                        self.state = MadiSyncState::Acquiring;
                    }
                }
                MadiSyncState::Holdover => {
                    if self.consecutive_valid_syncs >= self.policy.lock_acquire_frames {
                        self.state = MadiSyncState::Locked;
                    }
                }
                MadiSyncState::Locked => {}
            }
        } else {
            self.consecutive_valid_syncs = 0;
            self.consecutive_missed_syncs = self.consecutive_missed_syncs.saturating_add(1);
            match self.state {
                MadiSyncState::Locked => {
                    if self.consecutive_missed_syncs >= self.policy.loss_of_lock_threshold {
                        self.state = MadiSyncState::Unlocked;
                        self.total_sync_losses += 1;
                    } else {
                        self.state = MadiSyncState::Holdover;
                    }
                }
                MadiSyncState::Holdover => {
                    if self.consecutive_missed_syncs >= self.policy.loss_of_lock_threshold {
                        self.state = MadiSyncState::Unlocked;
                        self.total_sync_losses += 1;
                    }
                }
                MadiSyncState::Acquiring => {
                    self.state = MadiSyncState::Unlocked;
                }
                MadiSyncState::Unlocked => {}
            }
        }

        self.state
    }

    pub fn snapshot(&self) -> MadiSyncSnapshot {
        MadiSyncSnapshot {
            state: self.state,
            total_frames: self.total_frames,
            total_sync_losses: self.total_sync_losses,
            total_invalid_symbols: self.total_invalid_symbols,
            consecutive_valid_syncs: self.consecutive_valid_syncs,
            consecutive_missed_syncs: self.consecutive_missed_syncs,
            invalid_symbols_in_window: self.invalid_symbols_in_window,
        }
    }

    pub fn reset(&mut self) {
        self.state = MadiSyncState::Unlocked;
        self.total_frames = 0;
        self.total_sync_losses = 0;
        self.total_invalid_symbols = 0;
        self.consecutive_valid_syncs = 0;
        self.consecutive_missed_syncs = 0;
        self.invalid_symbols_in_window = 0;
        self.window_frame_progress = 0;
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MadiBandwidthPolicy {
    pub line_rate_bps: u64,
    pub payload_rate_bps: u64,
    pub min_varispeed_ppm: i64,
    pub max_varispeed_ppm: i64,
    pub sync_payload_bits_per_frame: u32,
}

impl Default for MadiBandwidthPolicy {
    fn default() -> Self {
        Self {
            line_rate_bps: 125_000_000,
            payload_rate_bps: 100_000_000,
            min_varispeed_ppm: -125_000,
            max_varispeed_ppm: 125_000,
            sync_payload_bits_per_frame: 8,
        }
    }
}

impl MadiBandwidthPolicy {
    pub fn validate(self) -> Result<(), MadiSpecError> {
        if self.line_rate_bps == 0 || self.payload_rate_bps == 0 {
            return Err(MadiSpecError::InvalidConfig {
                detail: "链路速率与有效载荷预算必须大于 0".to_string(),
            });
        }
        if self.min_varispeed_ppm > self.max_varispeed_ppm {
            return Err(MadiSpecError::InvalidConfig {
                detail: "Varispeed 下限不能大于上限".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadiBandwidthReport {
    pub format: MadiFrameFormat,
    pub rate_spec: MadiSampleRateSpec,
    pub active_logical_channels: u16,
    pub base_frame_rate_hz: u32,
    pub varispeed_ppm: i64,
    pub effective_frame_rate_hz: u64,
    pub payload_bps_required: u64,
    pub line_bps_required: u64,
    pub payload_utilization_ppm: u64,
    pub varispeed_in_range: bool,
    pub compliant: bool,
    pub notes: Vec<String>,
}

pub fn evaluate_varispeed_bandwidth(
    format: MadiFrameFormat,
    rate_spec: MadiSampleRateSpec,
    varispeed_ppm: i64,
    policy: &MadiBandwidthPolicy,
) -> Result<MadiBandwidthReport, MadiSpecError> {
    policy.validate()?;
    let varispeed_in_range =
        varispeed_ppm >= policy.min_varispeed_ppm && varispeed_ppm <= policy.max_varispeed_ppm;

    let scale_ppm = 1_000_000i128 + i128::from(varispeed_ppm);
    if scale_ppm <= 0 {
        return Err(MadiSpecError::VarispeedOutOfRange {
            ratio_ppm: varispeed_ppm,
            min_ppm: policy.min_varispeed_ppm,
            max_ppm: policy.max_varispeed_ppm,
        });
    }

    let base_frame_rate_hz = rate_spec.frame_rate_hz();
    let effective_frame_rate_hz =
        ((i128::from(base_frame_rate_hz) * scale_ppm) / 1_000_000i128) as u64;
    let payload_bits_per_frame =
        u128::from(format.payload_bits_per_frame() + policy.sync_payload_bits_per_frame);
    let payload_bps_required =
        ((payload_bits_per_frame * u128::from(base_frame_rate_hz) * (scale_ppm as u128))
            / 1_000_000u128) as u64;
    let line_bps_required = (payload_bps_required.saturating_mul(5)) / 4;
    let payload_utilization_ppm = ((u128::from(payload_bps_required) * 1_000_000u128)
        / u128::from(policy.payload_rate_bps)) as u64;

    let mut notes = Vec::new();
    let mut compliant = true;

    if !varispeed_in_range {
        compliant = false;
        notes.push(format!(
            "Varispeed 超出 ±12.5% 规范范围：当前 {varispeed_ppm} ppm"
        ));
    }
    if payload_bps_required > policy.payload_rate_bps {
        compliant = false;
        notes.push(format!(
            "有效载荷带宽超限：需要 {payload_bps_required} bps，预算 {} bps",
            policy.payload_rate_bps
        ));
    }
    if line_bps_required > policy.line_rate_bps {
        compliant = false;
        notes.push(format!(
            "4B5B 线路速率超限：需要 {line_bps_required} bps，预算 {} bps",
            policy.line_rate_bps
        ));
    }
    if compliant {
        notes.push(format!(
            "带宽合规：{}，有效通道 {}，利用率 {} ppm",
            format.label_zh(),
            rate_spec.smux.effective_channels(format),
            payload_utilization_ppm
        ));
    }

    Ok(MadiBandwidthReport {
        format,
        rate_spec,
        active_logical_channels: rate_spec.smux.effective_channels(format),
        base_frame_rate_hz,
        varispeed_ppm,
        effective_frame_rate_hz,
        payload_bps_required,
        line_bps_required,
        payload_utilization_ppm,
        varispeed_in_range,
        compliant,
        notes,
    })
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiLinkHealthStatus {
    Healthy,
    Degraded,
    Lost,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MadiFailoverReason {
    PrimaryHealthy,
    SyncLoss,
    ConsecutiveErrors,
    SignalMarginLow,
    LinkAbsent,
    ManualOverride,
    AutoFailback,
    DualLinkFailure,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MadiLinkTelemetry {
    pub link: MadiPhysicalLink,
    pub present: bool,
    pub sync_state: MadiSyncState,
    pub consecutive_missed_syncs: u32,
    pub consecutive_error_frames: u32,
    pub crc_error_count: u64,
    pub signal_margin_db_tenths: i32,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct MadiRedundancyPolicy {
    pub preferred_primary: MadiPhysicalLink,
    pub min_signal_margin_db_tenths: i32,
    pub max_consecutive_errors: u32,
    pub max_consecutive_missed_syncs: u32,
    pub failback_stable_frames: u64,
    pub allow_auto_failback: bool,
    pub manual_override: Option<MadiPhysicalLink>,
}

impl Default for MadiRedundancyPolicy {
    fn default() -> Self {
        Self {
            preferred_primary: MadiPhysicalLink::Optical,
            min_signal_margin_db_tenths: 30,
            max_consecutive_errors: 3,
            max_consecutive_missed_syncs: 2,
            failback_stable_frames: 128,
            allow_auto_failback: true,
            manual_override: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadiSwitchoverEvent {
    pub frame_index: u64,
    pub from_link: MadiPhysicalLink,
    pub to_link: MadiPhysicalLink,
    pub reason: MadiFailoverReason,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadiRedundancyArbiter {
    policy: MadiRedundancyPolicy,
    active_link: MadiPhysicalLink,
    health_by_link: BTreeMap<MadiPhysicalLink, MadiLinkHealthStatus>,
    degraded_links: BTreeSet<MadiPhysicalLink>,
    stable_frames_by_link: BTreeMap<MadiPhysicalLink, u64>,
    switchover_log: Vec<MadiSwitchoverEvent>,
    dual_link_failure: bool,
}

impl MadiRedundancyArbiter {
    pub fn new(policy: MadiRedundancyPolicy) -> Self {
        let initial = policy.manual_override.unwrap_or(policy.preferred_primary);
        let mut health_by_link = BTreeMap::new();
        health_by_link.insert(MadiPhysicalLink::Optical, MadiLinkHealthStatus::Healthy);
        health_by_link.insert(MadiPhysicalLink::Coax, MadiLinkHealthStatus::Healthy);
        let mut stable_frames_by_link = BTreeMap::new();
        stable_frames_by_link.insert(MadiPhysicalLink::Optical, 0);
        stable_frames_by_link.insert(MadiPhysicalLink::Coax, 0);
        Self {
            policy,
            active_link: initial,
            health_by_link,
            degraded_links: BTreeSet::new(),
            stable_frames_by_link,
            switchover_log: Vec::new(),
            dual_link_failure: false,
        }
    }

    pub fn classify_health(
        policy: &MadiRedundancyPolicy,
        telemetry: &MadiLinkTelemetry,
    ) -> (MadiLinkHealthStatus, MadiFailoverReason) {
        if !telemetry.present {
            return (MadiLinkHealthStatus::Lost, MadiFailoverReason::LinkAbsent);
        }
        if telemetry.sync_state == MadiSyncState::Unlocked
            || telemetry.consecutive_missed_syncs >= policy.max_consecutive_missed_syncs
        {
            return (MadiLinkHealthStatus::Lost, MadiFailoverReason::SyncLoss);
        }
        if telemetry.consecutive_error_frames >= policy.max_consecutive_errors {
            return (
                MadiLinkHealthStatus::Degraded,
                MadiFailoverReason::ConsecutiveErrors,
            );
        }
        if telemetry.signal_margin_db_tenths < policy.min_signal_margin_db_tenths {
            return (
                MadiLinkHealthStatus::Degraded,
                MadiFailoverReason::SignalMarginLow,
            );
        }
        if telemetry.sync_state == MadiSyncState::Holdover
            || telemetry.sync_state == MadiSyncState::Acquiring
        {
            return (MadiLinkHealthStatus::Degraded, MadiFailoverReason::SyncLoss);
        }
        (
            MadiLinkHealthStatus::Healthy,
            MadiFailoverReason::PrimaryHealthy,
        )
    }

    pub fn arbitrate(
        &mut self,
        frame_index: u64,
        optical: &MadiLinkTelemetry,
        coax: &MadiLinkTelemetry,
    ) -> Result<MadiPhysicalLink, MadiSpecError> {
        if optical.link != MadiPhysicalLink::Optical {
            return Err(MadiSpecError::MissingLinkTelemetry {
                link: MadiPhysicalLink::Optical,
            });
        }
        if coax.link != MadiPhysicalLink::Coax {
            return Err(MadiSpecError::MissingLinkTelemetry {
                link: MadiPhysicalLink::Coax,
            });
        }

        let (opt_health, opt_reason) = Self::classify_health(&self.policy, optical);
        let (coax_health, coax_reason) = Self::classify_health(&self.policy, coax);
        self.health_by_link
            .insert(MadiPhysicalLink::Optical, opt_health);
        self.health_by_link
            .insert(MadiPhysicalLink::Coax, coax_health);

        for (link, health) in [
            (MadiPhysicalLink::Optical, opt_health),
            (MadiPhysicalLink::Coax, coax_health),
        ] {
            if health == MadiLinkHealthStatus::Healthy {
                self.degraded_links.remove(&link);
                let count = self.stable_frames_by_link.entry(link).or_insert(0);
                *count = count.saturating_add(1);
            } else {
                self.degraded_links.insert(link);
                self.stable_frames_by_link.insert(link, 0);
            }
        }

        if let Some(target) = self.policy.manual_override {
            let target_health = if target == MadiPhysicalLink::Optical {
                opt_health
            } else {
                coax_health
            };
            if target_health != MadiLinkHealthStatus::Lost {
                self.dual_link_failure = false;
                if self.active_link != target {
                    let from_link = self.active_link;
                    self.active_link = target;
                    self.switchover_log.push(MadiSwitchoverEvent {
                        frame_index,
                        from_link,
                        to_link: target,
                        reason: MadiFailoverReason::ManualOverride,
                        summary: format!(
                            "按手动策略切换：{} -> {}",
                            from_link.label_zh(),
                            target.label_zh()
                        ),
                    });
                }
                return Ok(self.active_link);
            }
        }

        if opt_health == MadiLinkHealthStatus::Lost && coax_health == MadiLinkHealthStatus::Lost {
            self.dual_link_failure = true;
            return Err(MadiSpecError::NoHealthyLinkAvailable);
        }
        self.dual_link_failure = false;

        let active = self.active_link;
        let standby = active.other();
        let (active_health, active_reason) = if active == MadiPhysicalLink::Optical {
            (opt_health, opt_reason)
        } else {
            (coax_health, coax_reason)
        };
        let standby_health = if standby == MadiPhysicalLink::Optical {
            opt_health
        } else {
            coax_health
        };

        let should_failover = (active_health == MadiLinkHealthStatus::Lost
            && standby_health != MadiLinkHealthStatus::Lost)
            || (active_health == MadiLinkHealthStatus::Degraded
                && standby_health == MadiLinkHealthStatus::Healthy);

        if should_failover {
            self.active_link = standby;
            self.switchover_log.push(MadiSwitchoverEvent {
                frame_index,
                from_link: active,
                to_link: standby,
                reason: active_reason,
                summary: format!(
                    "触发无损热备切换：{} -> {}（原因：{active_reason:?}）",
                    active.label_zh(),
                    standby.label_zh()
                ),
            });
        } else if self.policy.allow_auto_failback
            && active != self.policy.preferred_primary
            && standby_health == MadiLinkHealthStatus::Healthy
        {
            let stable = self
                .stable_frames_by_link
                .get(&standby)
                .copied()
                .unwrap_or(0);
            if stable >= self.policy.failback_stable_frames {
                self.active_link = standby;
                self.switchover_log.push(MadiSwitchoverEvent {
                    frame_index,
                    from_link: active,
                    to_link: standby,
                    reason: MadiFailoverReason::AutoFailback,
                    summary: format!(
                        "主链路稳定恢复，执行自动回切：{} -> {}",
                        active.label_zh(),
                        standby.label_zh()
                    ),
                });
            }
        }

        Ok(self.active_link)
    }

    pub fn active_link(&self) -> MadiPhysicalLink {
        self.active_link
    }

    pub fn is_dual_link_failure(&self) -> bool {
        self.dual_link_failure
    }

    pub fn degraded_links(&self) -> &BTreeSet<MadiPhysicalLink> {
        &self.degraded_links
    }

    pub fn health_of(&self, link: MadiPhysicalLink) -> MadiLinkHealthStatus {
        self.health_by_link
            .get(&link)
            .copied()
            .unwrap_or(MadiLinkHealthStatus::Lost)
    }

    pub fn switchover_log(&self) -> &[MadiSwitchoverEvent] {
        &self.switchover_log
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadiSessionSpec {
    pub format: MadiFrameFormat,
    pub sample_rate_hz: u32,
    pub varispeed_ppm: i64,
    pub bandwidth_policy: MadiBandwidthPolicy,
    pub sync_policy: MadiSyncPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MadiComplianceSummary {
    pub fold_table_ok: bool,
    pub bandwidth: MadiBandwidthReport,
    pub effective_channels: u16,
    pub smux_mode: MadiSmuxMode,
}

pub fn evaluate_madi_session(
    spec: &MadiSessionSpec,
) -> Result<MadiComplianceSummary, MadiSpecError> {
    spec.sync_policy.validate()?;
    let rate_spec = MadiSampleRateSpec::from_hz(spec.sample_rate_hz)?;
    verify_fold_table_bijection(spec.format, rate_spec.smux)?;
    let bandwidth = evaluate_varispeed_bandwidth(
        spec.format,
        rate_spec,
        spec.varispeed_ppm,
        &spec.bandwidth_policy,
    )?;
    Ok(MadiComplianceSummary {
        fold_table_ok: true,
        effective_channels: bandwidth.active_logical_channels,
        smux_mode: rate_spec.smux,
        bandwidth,
    })
}

#[cfg(test)]
mod tests;
