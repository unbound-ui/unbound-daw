use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA_BYTE: u8 = 127;
const MAX_SONG_ID_BYTES: usize = 96;
const MAX_SONG_TITLE_BYTES: usize = 160;
const MAX_CROSSFADE_LIMIT_MS: u32 = 30_000;
const MAX_DEBOUNCE_LIMIT_MS: u32 = 5_000;
const MAX_ARM_TIMEOUT_LIMIT_MS: u32 = 120_000;
const MAX_PRELOAD_SLOTS_LIMIT: usize = 64;
const MAX_BINDINGS_LIMIT: usize = 512;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_BPM_CENTI: u32 = 2_000;
const MAX_BPM_CENTI: u32 = 40_000;
const MAX_AUDIT_CAPACITY: usize = 2_048;
const CC_BANK_SELECT_MSB: u8 = 0;
const CC_BANK_SELECT_LSB: u8 = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SongJumpArmError {
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidDataByte {
        field: &'static str,
        value: u8,
    },
    EmptySongId,
    EmptySongTitle,
    SongIdTooLong {
        len: usize,
        max: usize,
    },
    SongTitleTooLong {
        len: usize,
        max: usize,
    },
    DuplicateSongId {
        song_id: String,
    },
    DuplicateProgramBinding {
        channel: u8,
        bank_msb: u8,
        bank_lsb: u8,
        program: u8,
    },
    SongNotFound {
        song_id: String,
    },
    PreloadSlotCapacityExceeded {
        max_slots: usize,
    },
    MaxBindingsExceeded {
        max_bindings: usize,
    },
    InvalidCrossfadeMs {
        value_ms: u32,
        max_ms: u32,
    },
    InvalidDebounceMs {
        value_ms: u32,
        max_ms: u32,
    },
    InvalidArmTimeoutMs {
        value_ms: u32,
        max_ms: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidPreloadProgress {
        permille: u16,
    },
    InvalidBpm {
        bpm_centi: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidChannelMask {
        mask: u16,
    },
    InvalidAuditCapacity {
        capacity: usize,
        max_capacity: usize,
    },
    InvalidPreloadSlotLimit {
        max_slots: usize,
        upper_bound: usize,
    },
    TimestampMonotonicityViolation {
        previous_ms: u64,
        incoming_ms: u64,
    },
    NoArmedTarget,
    TransitionBlockedPreloadFailed {
        song_id: String,
        code: u32,
    },
    TransitionBlockedNotReady {
        song_id: String,
    },
    TransitionRejectedLocked {
        song_id: String,
    },
    InvalidPpq {
        ppq: u32,
    },
}

impl SongJumpArmError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidMidiChannel { channel } => {
                format!("MIDI 通道号无效：{channel}（允许范围 0..={MAX_MIDI_CHANNEL}）")
            }
            Self::InvalidDataByte { field, value } => {
                format!("MIDI 数据字节越界：{field}={value}（允许范围 0..={MAX_MIDI_DATA_BYTE}）")
            }
            Self::EmptySongId => "曲目标识不能为空".to_string(),
            Self::EmptySongTitle => "曲目标题不能为空".to_string(),
            Self::SongIdTooLong { len, max } => {
                format!("曲目标识字节长度超限：{len} > {max}")
            }
            Self::SongTitleTooLong { len, max } => {
                format!("曲目标题字节长度超限：{len} > {max}")
            }
            Self::DuplicateSongId { song_id } => {
                format!("曲目标识重复注册：{song_id}")
            }
            Self::DuplicateProgramBinding {
                channel,
                bank_msb,
                bank_lsb,
                program,
            } => format!(
                "MIDI PC 映射冲突：通道={channel} 音色库高位={bank_msb} 音色库低位={bank_lsb} 音色号={program}"
            ),
            Self::SongNotFound { song_id } => {
                format!("未找到对应曲目：{song_id}")
            }
            Self::PreloadSlotCapacityExceeded { max_slots } => {
                format!("预载槽位已满，上限为 {max_slots}")
            }
            Self::MaxBindingsExceeded { max_bindings } => {
                format!("PC 映射数量超过上限 {max_bindings}")
            }
            Self::InvalidCrossfadeMs { value_ms, max_ms } => {
                format!("交叉淡化时长无效：{value_ms}ms（上限 {max_ms}ms）")
            }
            Self::InvalidDebounceMs { value_ms, max_ms } => {
                format!("防抖窗口时长无效：{value_ms}ms（上限 {max_ms}ms）")
            }
            Self::InvalidArmTimeoutMs { value_ms, max_ms } => {
                format!("待命超时时长无效：{value_ms}ms（上限 {max_ms}ms）")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率超出支持范围：{sample_rate_hz}Hz（允许 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}Hz）"
                )
            }
            Self::InvalidPreloadProgress { permille } => {
                format!("预载进度千分比无效：{permille}（允许范围 0..=1000）")
            }
            Self::InvalidBpm { bpm_centi } => {
                format!(
                    "曲目速度超出范围：{bpm_centi}（百分之一 BPM，允许 {MIN_BPM_CENTI}..={MAX_BPM_CENTI}）"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => format!("拍号无效：{numerator}/{denominator}"),
            Self::InvalidChannelMask { mask } => {
                format!("通道过滤掩码无效：0x{mask:04x}（至少需启用一个通道）")
            }
            Self::InvalidAuditCapacity {
                capacity,
                max_capacity,
            } => format!("审计日志容量无效：{capacity}（允许 1..={max_capacity}）"),
            Self::InvalidPreloadSlotLimit {
                max_slots,
                upper_bound,
            } => format!("预载槽位上限无效：{max_slots}（允许 1..={upper_bound}）"),
            Self::TimestampMonotonicityViolation {
                previous_ms,
                incoming_ms,
            } => format!("事件时间戳倒退：上一次={previous_ms}ms 当前={incoming_ms}ms"),
            Self::NoArmedTarget => "当前没有已待命的目标曲目".to_string(),
            Self::TransitionBlockedPreloadFailed { song_id, code } => {
                format!("目标曲目预载失败，禁止跳转：{song_id}（错误码={code}）")
            }
            Self::TransitionBlockedNotReady { song_id } => {
                format!("目标曲目尚未预载就绪，暂不能提交跳转：{song_id}")
            }
            Self::TransitionRejectedLocked { song_id } => {
                format!("目标曲目处于安全锁止状态，拒绝跳转：{song_id}")
            }
            Self::InvalidPpq { ppq } => {
                format!("每拍时钟分辨率 PPQ 无效：{ppq}（必须大于 0）")
            }
        }
    }
}

impl fmt::Display for SongJumpArmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for SongJumpArmError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BankSelectMode {
    IgnoreBank,
    MsbOnly,
    LsbOnly,
    Full14Bit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum JumpTransitionMode {
    Immediate,
    BarQuantized,
    BeatQuantized,
    EndOfSection,
    EndOfSong,
    ManualArmOnly,
}

impl JumpTransitionMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Immediate => "立即切换",
            Self::BarQuantized => "小节边界量化切换",
            Self::BeatQuantized => "节拍边界量化切换",
            Self::EndOfSection => "段落结尾切换",
            Self::EndOfSong => "曲目结尾切换",
            Self::ManualArmOnly => "仅手动预载待命",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreloadSlotState {
    Empty,
    Preloading { progress_permille: u16 },
    Ready,
    Active,
    Cooldown,
    Failed { code: u32 },
}

impl PreloadSlotState {
    pub fn validate(self) -> Result<(), SongJumpArmError> {
        if let Self::Preloading { progress_permille } = self
            && progress_permille > 1_000
        {
            return Err(SongJumpArmError::InvalidPreloadProgress {
                permille: progress_permille,
            });
        }
        Ok(())
    }

    pub fn is_jump_ready(self) -> bool {
        matches!(self, Self::Ready | Self::Active)
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::Empty => "空槽位".to_string(),
            Self::Preloading { progress_permille } => {
                let pct = progress_permille / 10;
                format!("预载中 {pct}%")
            }
            Self::Ready => "预载就绪".to_string(),
            Self::Active => "正在播放".to_string(),
            Self::Cooldown => "冷却回收中".to_string(),
            Self::Failed { code } => format!("预载失败({code})"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArmConfirmationPolicy {
    DirectJump,
    RequireManualConfirm,
    ConfirmWithinWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DebounceStrategy {
    DropDuplicates,
    LastWinsCoalesce,
    LockoutWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelFilter {
    Any,
    Single { channel: u8 },
    Mask { bits: u16 },
}

impl ChannelFilter {
    pub fn validate(self) -> Result<(), SongJumpArmError> {
        match self {
            Self::Any => Ok(()),
            Self::Single { channel } => validate_midi_channel(channel),
            Self::Mask { bits } => {
                if bits == 0 {
                    Err(SongJumpArmError::InvalidChannelMask { mask: bits })
                } else {
                    Ok(())
                }
            }
        }
    }

    pub fn allows(self, channel: u8) -> bool {
        if channel > MAX_MIDI_CHANNEL {
            return false;
        }
        match self {
            Self::Any => true,
            Self::Single { channel: expected } => channel == expected,
            Self::Mask { bits } => (bits & (1u16 << u16::from(channel))) != 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MidiBankProgram {
    pub channel: u8,
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub program: u8,
}

impl MidiBankProgram {
    pub fn new(
        channel: u8,
        bank_msb: u8,
        bank_lsb: u8,
        program: u8,
    ) -> Result<Self, SongJumpArmError> {
        let value = Self {
            channel,
            bank_msb,
            bank_lsb,
            program,
        };
        value.validate()?;
        Ok(value)
    }

    pub fn validate(&self) -> Result<(), SongJumpArmError> {
        validate_midi_channel(self.channel)?;
        validate_data_byte("bank_msb", self.bank_msb)?;
        validate_data_byte("bank_lsb", self.bank_lsb)?;
        validate_data_byte("program", self.program)?;
        Ok(())
    }

    pub fn bank_14bit(&self) -> u16 {
        (u16::from(self.bank_msb) << 7) | u16::from(self.bank_lsb)
    }

    pub fn to_binding_key(
        &self,
        bank_mode: BankSelectMode,
        channel_filter: ChannelFilter,
    ) -> BindingKey {
        let channel_key = match channel_filter {
            ChannelFilter::Any => 255,
            ChannelFilter::Single { .. } | ChannelFilter::Mask { .. } => self.channel,
        };
        let (msb, lsb) = match bank_mode {
            BankSelectMode::IgnoreBank => (0, 0),
            BankSelectMode::MsbOnly => (self.bank_msb, 0),
            BankSelectMode::LsbOnly => (0, self.bank_lsb),
            BankSelectMode::Full14Bit => (self.bank_msb, self.bank_lsb),
        };
        BindingKey {
            channel_key,
            bank_msb: msb,
            bank_lsb: lsb,
            program: self.program,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BindingKey {
    pub channel_key: u8,
    pub bank_msb: u8,
    pub bank_lsb: u8,
    pub program: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongJumpTargetSpec {
    pub song_id: String,
    pub title: String,
    pub binding: MidiBankProgram,
    pub transition_mode: JumpTransitionMode,
    pub crossfade_ms: u32,
    pub bpm_centi: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub preload_priority: u8,
    pub preload_estimated_ms: u32,
    pub safe_reentry_locked: bool,
}

impl SongJumpTargetSpec {
    pub fn validate(&self, config: &JumpArmConfig) -> Result<(), SongJumpArmError> {
        if self.song_id.trim().is_empty() {
            return Err(SongJumpArmError::EmptySongId);
        }
        if self.song_id.len() > MAX_SONG_ID_BYTES {
            return Err(SongJumpArmError::SongIdTooLong {
                len: self.song_id.len(),
                max: MAX_SONG_ID_BYTES,
            });
        }
        if self.title.trim().is_empty() {
            return Err(SongJumpArmError::EmptySongTitle);
        }
        if self.title.len() > MAX_SONG_TITLE_BYTES {
            return Err(SongJumpArmError::SongTitleTooLong {
                len: self.title.len(),
                max: MAX_SONG_TITLE_BYTES,
            });
        }
        self.binding.validate()?;
        if self.crossfade_ms > config.max_crossfade_ms {
            return Err(SongJumpArmError::InvalidCrossfadeMs {
                value_ms: self.crossfade_ms,
                max_ms: config.max_crossfade_ms,
            });
        }
        if !(MIN_BPM_CENTI..=MAX_BPM_CENTI).contains(&self.bpm_centi) {
            return Err(SongJumpArmError::InvalidBpm {
                bpm_centi: self.bpm_centi,
            });
        }
        let denom_ok = matches!(self.time_sig_denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.time_sig_numerator == 0 || self.time_sig_numerator > 32 || !denom_ok {
            return Err(SongJumpArmError::InvalidTimeSignature {
                numerator: self.time_sig_numerator,
                denominator: self.time_sig_denominator,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpArmConfig {
    pub bank_mode: BankSelectMode,
    pub channel_filter: ChannelFilter,
    pub confirmation_policy: ArmConfirmationPolicy,
    pub debounce_strategy: DebounceStrategy,
    pub debounce_window_ms: u32,
    pub arm_timeout_ms: u32,
    pub max_preload_slots: usize,
    pub max_crossfade_ms: u32,
    pub sample_rate_hz: u32,
    pub audit_capacity: usize,
    pub allow_immediate_when_stopped: bool,
    pub preload_window_ahead: usize,
}

impl JumpArmConfig {
    pub fn default_config() -> Self {
        Self {
            bank_mode: BankSelectMode::Full14Bit,
            channel_filter: ChannelFilter::Single { channel: 0 },
            confirmation_policy: ArmConfirmationPolicy::DirectJump,
            debounce_strategy: DebounceStrategy::LastWinsCoalesce,
            debounce_window_ms: 80,
            arm_timeout_ms: 15_000,
            max_preload_slots: 8,
            max_crossfade_ms: 4_000,
            sample_rate_hz: 48_000,
            audit_capacity: 256,
            allow_immediate_when_stopped: true,
            preload_window_ahead: 3,
        }
    }

    pub fn live_stage_strict() -> Self {
        Self {
            bank_mode: BankSelectMode::Full14Bit,
            channel_filter: ChannelFilter::Single { channel: 0 },
            confirmation_policy: ArmConfirmationPolicy::ConfirmWithinWindow,
            debounce_strategy: DebounceStrategy::LockoutWindow,
            debounce_window_ms: 150,
            arm_timeout_ms: 8_000,
            max_preload_slots: 6,
            max_crossfade_ms: 2_000,
            sample_rate_hz: 48_000,
            audit_capacity: 512,
            allow_immediate_when_stopped: false,
            preload_window_ahead: 2,
        }
    }

    pub fn rehearsal_relaxed() -> Self {
        Self {
            bank_mode: BankSelectMode::IgnoreBank,
            channel_filter: ChannelFilter::Any,
            confirmation_policy: ArmConfirmationPolicy::DirectJump,
            debounce_strategy: DebounceStrategy::DropDuplicates,
            debounce_window_ms: 40,
            arm_timeout_ms: 30_000,
            max_preload_slots: 12,
            max_crossfade_ms: 6_000,
            sample_rate_hz: 48_000,
            audit_capacity: 256,
            allow_immediate_when_stopped: true,
            preload_window_ahead: 4,
        }
    }

    pub fn validate(&self) -> Result<(), SongJumpArmError> {
        self.channel_filter.validate()?;
        if self.debounce_window_ms > MAX_DEBOUNCE_LIMIT_MS {
            return Err(SongJumpArmError::InvalidDebounceMs {
                value_ms: self.debounce_window_ms,
                max_ms: MAX_DEBOUNCE_LIMIT_MS,
            });
        }
        if self.arm_timeout_ms == 0 || self.arm_timeout_ms > MAX_ARM_TIMEOUT_LIMIT_MS {
            return Err(SongJumpArmError::InvalidArmTimeoutMs {
                value_ms: self.arm_timeout_ms,
                max_ms: MAX_ARM_TIMEOUT_LIMIT_MS,
            });
        }
        if self.max_preload_slots == 0 || self.max_preload_slots > MAX_PRELOAD_SLOTS_LIMIT {
            return Err(SongJumpArmError::InvalidPreloadSlotLimit {
                max_slots: self.max_preload_slots,
                upper_bound: MAX_PRELOAD_SLOTS_LIMIT,
            });
        }
        if self.max_crossfade_ms > MAX_CROSSFADE_LIMIT_MS {
            return Err(SongJumpArmError::InvalidCrossfadeMs {
                value_ms: self.max_crossfade_ms,
                max_ms: MAX_CROSSFADE_LIMIT_MS,
            });
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(SongJumpArmError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.audit_capacity == 0 || self.audit_capacity > MAX_AUDIT_CAPACITY {
            return Err(SongJumpArmError::InvalidAuditCapacity {
                capacity: self.audit_capacity,
                max_capacity: MAX_AUDIT_CAPACITY,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiMessageKind {
    ControlChange { controller: u8, value: u8 },
    ProgramChange { program: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IncomingMidiMessage {
    pub timestamp_ms: u64,
    pub channel: u8,
    pub kind: MidiMessageKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportSnapshot {
    pub playing: bool,
    pub bar_index: u64,
    pub beat_in_bar: u8,
    pub tick_in_beat: u32,
    pub ppq: u32,
    pub bpm_centi: u32,
    pub section_remaining_beats: u32,
    pub song_remaining_beats: u32,
}

impl TransportSnapshot {
    pub fn validate(&self) -> Result<(), SongJumpArmError> {
        if self.ppq == 0 {
            return Err(SongJumpArmError::InvalidPpq { ppq: self.ppq });
        }
        if !(MIN_BPM_CENTI..=MAX_BPM_CENTI).contains(&self.bpm_centi) {
            return Err(SongJumpArmError::InvalidBpm {
                bpm_centi: self.bpm_centi,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpArmPhase {
    Idle,
    PreloadingTarget,
    ArmedReady,
    AwaitingConfirm,
    Committed,
    Disarmed,
    Blocked,
}

impl JumpArmPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::PreloadingTarget => "目标预载中",
            Self::ArmedReady => "已待命就绪",
            Self::AwaitingConfirm => "等待手动确认",
            Self::Committed => "已提交跳转",
            Self::Disarmed => "已撤除待命",
            Self::Blocked => "被阻塞",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArmedJumpState {
    pub phase: JumpArmPhase,
    pub target_song_id: Option<String>,
    pub source_song_id: Option<String>,
    pub triggered_by: Option<MidiBankProgram>,
    pub armed_at_ms: u64,
    pub expires_at_ms: Option<u64>,
    pub scheduled_bar: Option<u64>,
    pub scheduled_beat: Option<u8>,
    pub transition_mode: JumpTransitionMode,
    pub crossfade_ms: u32,
    pub crossfade_samples: u64,
    pub preload_state: PreloadSlotState,
    pub last_reason_zh: String,
}

impl ArmedJumpState {
    fn idle() -> Self {
        Self {
            phase: JumpArmPhase::Idle,
            target_song_id: None,
            source_song_id: None,
            triggered_by: None,
            armed_at_ms: 0,
            expires_at_ms: None,
            scheduled_bar: None,
            scheduled_beat: None,
            transition_mode: JumpTransitionMode::BarQuantized,
            crossfade_ms: 0,
            crossfade_samples: 0,
            preload_state: PreloadSlotState::Empty,
            last_reason_zh: "等待 MIDI Program Change 指令".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpOutcome {
    Ignored,
    BankUpdated,
    PreloadingStarted,
    ArmedPendingConfirm,
    ArmedReady,
    Debounced,
    Expired,
    Committed,
    Cancelled,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpTransitionIntent {
    pub song_id: String,
    pub source_song_id: Option<String>,
    pub crossfade_ms: u32,
    pub crossfade_samples: u64,
    pub transition_mode: JumpTransitionMode,
    pub scheduled_bar: Option<u64>,
    pub scheduled_beat: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JumpAuditEvent {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub outcome: JumpOutcome,
    pub song_id: Option<String>,
    pub binding: Option<MidiBankProgram>,
    pub detail_zh: String,
}

#[derive(Debug, Clone)]
pub struct MidiProgramChangeSongJumpArmEngine {
    config: JumpArmConfig,
    songs: BTreeMap<String, SongJumpTargetSpec>,
    bindings: BTreeMap<BindingKey, String>,
    preload_slots: BTreeMap<String, PreloadSlotState>,
    channel_banks: BTreeMap<u8, (u8, u8)>,
    active_song_id: Option<String>,
    armed: ArmedJumpState,
    last_pc_timestamp_ms: Option<u64>,
    last_timestamp_ms: Option<u64>,
    last_accepted_binding: Option<MidiBankProgram>,
    next_audit_seq: u64,
    audit_log: VecDeque<JumpAuditEvent>,
}

impl MidiProgramChangeSongJumpArmEngine {
    pub fn new(config: JumpArmConfig) -> Result<Self, SongJumpArmError> {
        config.validate()?;
        Ok(Self {
            config,
            songs: BTreeMap::new(),
            bindings: BTreeMap::new(),
            preload_slots: BTreeMap::new(),
            channel_banks: BTreeMap::new(),
            active_song_id: None,
            armed: ArmedJumpState::idle(),
            last_pc_timestamp_ms: None,
            last_timestamp_ms: None,
            last_accepted_binding: None,
            next_audit_seq: 1,
            audit_log: VecDeque::new(),
        })
    }

    pub fn config(&self) -> &JumpArmConfig {
        &self.config
    }

    pub fn active_song_id(&self) -> Option<&str> {
        self.active_song_id.as_deref()
    }

    pub fn armed_state(&self) -> &ArmedJumpState {
        &self.armed
    }

    pub fn song_count(&self) -> usize {
        self.songs.len()
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn preload_slot_state(&self, song_id: &str) -> PreloadSlotState {
        self.preload_slots
            .get(song_id)
            .copied()
            .unwrap_or(PreloadSlotState::Empty)
    }

    pub fn audit_log(&self) -> &VecDeque<JumpAuditEvent> {
        &self.audit_log
    }

    pub fn register_song(&mut self, spec: SongJumpTargetSpec) -> Result<(), SongJumpArmError> {
        spec.validate(&self.config)?;
        if self.bindings.len() >= MAX_BINDINGS_LIMIT {
            return Err(SongJumpArmError::MaxBindingsExceeded {
                max_bindings: MAX_BINDINGS_LIMIT,
            });
        }
        if self.songs.contains_key(&spec.song_id) {
            return Err(SongJumpArmError::DuplicateSongId {
                song_id: spec.song_id,
            });
        }
        let key = spec
            .binding
            .to_binding_key(self.config.bank_mode, self.config.channel_filter);
        if self.bindings.contains_key(&key) {
            return Err(SongJumpArmError::DuplicateProgramBinding {
                channel: spec.binding.channel,
                bank_msb: spec.binding.bank_msb,
                bank_lsb: spec.binding.bank_lsb,
                program: spec.binding.program,
            });
        }
        let id = spec.song_id.clone();
        self.bindings.insert(key, id.clone());
        self.songs.insert(id, spec);
        Ok(())
    }

    pub fn unregister_song(
        &mut self,
        song_id: &str,
    ) -> Result<SongJumpTargetSpec, SongJumpArmError> {
        let spec = self
            .songs
            .remove(song_id)
            .ok_or_else(|| SongJumpArmError::SongNotFound {
                song_id: song_id.to_string(),
            })?;
        let key = spec
            .binding
            .to_binding_key(self.config.bank_mode, self.config.channel_filter);
        self.bindings.remove(&key);
        self.preload_slots.remove(song_id);
        if self.active_song_id.as_deref() == Some(song_id) {
            self.active_song_id = None;
        }
        if self.armed.target_song_id.as_deref() == Some(song_id) {
            self.armed = ArmedJumpState::idle();
            self.armed.phase = JumpArmPhase::Disarmed;
            self.armed.last_reason_zh = "已待命的目标曲目被移除，自动撤除待命".to_string();
        }
        Ok(spec)
    }

    pub fn set_active_song(&mut self, song_id: &str) -> Result<(), SongJumpArmError> {
        if !self.songs.contains_key(song_id) {
            return Err(SongJumpArmError::SongNotFound {
                song_id: song_id.to_string(),
            });
        }
        if let Some(prev) = self.active_song_id.clone()
            && prev != song_id
            && self.preload_slots.get(&prev) == Some(&PreloadSlotState::Active)
        {
            self.preload_slots.insert(prev, PreloadSlotState::Cooldown);
        }
        self.ensure_preload_slot_capacity(song_id)?;
        self.preload_slots
            .insert(song_id.to_string(), PreloadSlotState::Active);
        self.active_song_id = Some(song_id.to_string());
        Ok(())
    }

    pub fn update_preload_state(
        &mut self,
        song_id: &str,
        state: PreloadSlotState,
    ) -> Result<(), SongJumpArmError> {
        state.validate()?;
        if !self.songs.contains_key(song_id) {
            return Err(SongJumpArmError::SongNotFound {
                song_id: song_id.to_string(),
            });
        }
        if matches!(state, PreloadSlotState::Empty) {
            self.preload_slots.remove(song_id);
        } else {
            self.ensure_preload_slot_capacity(song_id)?;
            self.preload_slots.insert(song_id.to_string(), state);
        }
        if self.armed.target_song_id.as_deref() == Some(song_id) {
            self.armed.preload_state = state;
            match state {
                PreloadSlotState::Ready | PreloadSlotState::Active => {
                    if self.armed.phase == JumpArmPhase::PreloadingTarget {
                        self.armed.phase = match self.config.confirmation_policy {
                            ArmConfirmationPolicy::DirectJump => JumpArmPhase::ArmedReady,
                            ArmConfirmationPolicy::RequireManualConfirm
                            | ArmConfirmationPolicy::ConfirmWithinWindow => {
                                JumpArmPhase::AwaitingConfirm
                            }
                        };
                        self.armed.last_reason_zh = "目标曲目预载就绪，已切换为待命".to_string();
                    }
                }
                PreloadSlotState::Failed { code } => {
                    self.armed.phase = JumpArmPhase::Blocked;
                    self.armed.last_reason_zh = format!("目标曲目预载失败（错误码={code}）");
                }
                PreloadSlotState::Preloading { .. }
                | PreloadSlotState::Empty
                | PreloadSlotState::Cooldown => {}
            }
        }
        Ok(())
    }

    pub fn lookup_song_by_binding(&self, binding: &MidiBankProgram) -> Option<&SongJumpTargetSpec> {
        let key = binding.to_binding_key(self.config.bank_mode, self.config.channel_filter);
        let song_id = self.bindings.get(&key)?;
        self.songs.get(song_id)
    }

    pub fn process_midi_message(
        &mut self,
        msg: IncomingMidiMessage,
        transport: &TransportSnapshot,
    ) -> Result<JumpOutcome, SongJumpArmError> {
        validate_midi_channel(msg.channel)?;
        transport.validate()?;
        self.record_timestamp(msg.timestamp_ms)?;
        if !self.config.channel_filter.allows(msg.channel) {
            self.push_audit(
                msg.timestamp_ms,
                JumpOutcome::Ignored,
                None,
                None,
                format!("通道 {} 未在过滤规则中启用，已忽略", msg.channel),
            );
            return Ok(JumpOutcome::Ignored);
        }
        match msg.kind {
            MidiMessageKind::ControlChange { controller, value } => {
                validate_data_byte("cc_controller", controller)?;
                validate_data_byte("cc_value", value)?;
                let entry = self.channel_banks.entry(msg.channel).or_insert((0, 0));
                if controller == CC_BANK_SELECT_MSB {
                    entry.0 = value;
                    self.push_audit(
                        msg.timestamp_ms,
                        JumpOutcome::BankUpdated,
                        None,
                        None,
                        format!("通道 {} 音色库高位更新为 {}", msg.channel, value),
                    );
                    Ok(JumpOutcome::BankUpdated)
                } else if controller == CC_BANK_SELECT_LSB {
                    entry.1 = value;
                    self.push_audit(
                        msg.timestamp_ms,
                        JumpOutcome::BankUpdated,
                        None,
                        None,
                        format!("通道 {} 音色库低位更新为 {}", msg.channel, value),
                    );
                    Ok(JumpOutcome::BankUpdated)
                } else {
                    Ok(JumpOutcome::Ignored)
                }
            }
            MidiMessageKind::ProgramChange { program } => {
                validate_data_byte("program", program)?;
                let (bank_msb, bank_lsb) = self
                    .channel_banks
                    .get(&msg.channel)
                    .copied()
                    .unwrap_or((0, 0));
                let binding = MidiBankProgram::new(msg.channel, bank_msb, bank_lsb, program)?;
                self.handle_program_change(msg.timestamp_ms, binding, transport)
            }
        }
    }

    pub fn confirm_armed_jump(
        &mut self,
        timestamp_ms: u64,
        transport: &TransportSnapshot,
    ) -> Result<JumpTransitionIntent, SongJumpArmError> {
        transport.validate()?;
        self.record_timestamp(timestamp_ms)?;
        if let Some(expires_at) = self.armed.expires_at_ms
            && timestamp_ms > expires_at
        {
            self.expire_armed_internal(timestamp_ms);
            return Err(SongJumpArmError::NoArmedTarget);
        }
        let target_id = self
            .armed
            .target_song_id
            .clone()
            .ok_or(SongJumpArmError::NoArmedTarget)?;
        let slot_state = self.preload_slot_state(&target_id);
        match slot_state {
            PreloadSlotState::Failed { code } => {
                return Err(SongJumpArmError::TransitionBlockedPreloadFailed {
                    song_id: target_id,
                    code,
                });
            }
            PreloadSlotState::Ready | PreloadSlotState::Active => {}
            PreloadSlotState::Empty
            | PreloadSlotState::Preloading { .. }
            | PreloadSlotState::Cooldown => {
                return Err(SongJumpArmError::TransitionBlockedNotReady { song_id: target_id });
            }
        }
        let intent = self.commit_armed_internal(timestamp_ms, &target_id);
        Ok(intent)
    }

    pub fn cancel_armed_jump(
        &mut self,
        timestamp_ms: u64,
        reason_zh: &str,
    ) -> Result<(), SongJumpArmError> {
        self.record_timestamp(timestamp_ms)?;
        let prev_song = self.armed.target_song_id.clone();
        let prev_binding = self.armed.triggered_by;
        self.armed = ArmedJumpState::idle();
        self.armed.phase = JumpArmPhase::Disarmed;
        self.armed.last_reason_zh = reason_zh.to_string();
        self.push_audit(
            timestamp_ms,
            JumpOutcome::Cancelled,
            prev_song,
            prev_binding,
            format!("已取消待命跳转：{reason_zh}"),
        );
        Ok(())
    }

    pub fn tick(
        &mut self,
        now_ms: u64,
        transport: &TransportSnapshot,
    ) -> Result<Option<JumpTransitionIntent>, SongJumpArmError> {
        transport.validate()?;
        self.record_timestamp(now_ms)?;
        if self.armed.target_song_id.is_none() {
            return Ok(None);
        }
        if let Some(expires_at) = self.armed.expires_at_ms
            && now_ms > expires_at
        {
            self.expire_armed_internal(now_ms);
            return Ok(None);
        }
        if self.armed.phase != JumpArmPhase::ArmedReady {
            return Ok(None);
        }
        if self.config.confirmation_policy != ArmConfirmationPolicy::DirectJump {
            return Ok(None);
        }
        let target_id = match self.armed.target_song_id.clone() {
            Some(id) => id,
            None => return Ok(None),
        };
        if !self.preload_slot_state(&target_id).is_jump_ready() {
            return Ok(None);
        }
        let reached = match self.armed.transition_mode {
            JumpTransitionMode::Immediate => true,
            JumpTransitionMode::ManualArmOnly => false,
            JumpTransitionMode::BarQuantized => match self.armed.scheduled_bar {
                Some(bar) => {
                    !transport.playing && self.config.allow_immediate_when_stopped
                        || transport.bar_index >= bar
                }
                None => true,
            },
            JumpTransitionMode::BeatQuantized => {
                match (self.armed.scheduled_bar, self.armed.scheduled_beat) {
                    (Some(bar), Some(beat)) => {
                        (!transport.playing && self.config.allow_immediate_when_stopped)
                            || transport.bar_index > bar
                            || (transport.bar_index == bar && transport.beat_in_bar >= beat)
                    }
                    _ => true,
                }
            }
            JumpTransitionMode::EndOfSection => {
                (!transport.playing && self.config.allow_immediate_when_stopped)
                    || transport.section_remaining_beats == 0
            }
            JumpTransitionMode::EndOfSong => {
                (!transport.playing && self.config.allow_immediate_when_stopped)
                    || transport.song_remaining_beats == 0
            }
        };
        if reached {
            Ok(Some(self.commit_armed_internal(now_ms, &target_id)))
        } else {
            Ok(None)
        }
    }

    pub fn recommend_preload_window(&self) -> Vec<String> {
        let mut candidates: Vec<(u8, String)> = self
            .songs
            .values()
            .filter(|spec| Some(spec.song_id.as_str()) != self.active_song_id.as_deref())
            .filter(|spec| {
                !matches!(
                    self.preload_slot_state(&spec.song_id),
                    PreloadSlotState::Failed { .. }
                )
            })
            .map(|spec| (spec.preload_priority, spec.song_id.clone()))
            .collect();
        candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let limit = self
            .config
            .preload_window_ahead
            .min(self.config.max_preload_slots);
        candidates
            .into_iter()
            .take(limit)
            .map(|(_, id)| id)
            .collect()
    }

    pub fn export_binding_table_lines(&self) -> Vec<String> {
        let mut rows = Vec::with_capacity(self.bindings.len());
        for (key, song_id) in &self.bindings {
            if let Some(spec) = self.songs.get(song_id) {
                let slot = self.preload_slot_state(song_id).label_zh();
                rows.push(format!(
                    "ch={} msb={} lsb={} pc={} -> {} ({}) [{}] [{}]",
                    key.channel_key,
                    key.bank_msb,
                    key.bank_lsb,
                    key.program,
                    spec.song_id,
                    spec.title,
                    spec.transition_mode.label_zh(),
                    slot
                ));
            }
        }
        rows
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        for (key, song_id) in &self.bindings {
            hash = fnv1a_update(
                hash,
                &[key.channel_key, key.bank_msb, key.bank_lsb, key.program],
            );
            hash = fnv1a_update(hash, song_id.as_bytes());
            if let Some(spec) = self.songs.get(song_id) {
                hash = fnv1a_update(hash, &spec.crossfade_ms.to_le_bytes());
                hash = fnv1a_update(hash, &spec.bpm_centi.to_le_bytes());
                hash = fnv1a_update(
                    hash,
                    &[spec.preload_priority, u8::from(spec.safe_reentry_locked)],
                );
            }
        }
        hash
    }

    pub fn summary_report_zh(&self) -> String {
        let ready_count = self
            .preload_slots
            .values()
            .filter(|state| state.is_jump_ready())
            .count();
        let failed_count = self
            .preload_slots
            .values()
            .filter(|state| matches!(state, PreloadSlotState::Failed { .. }))
            .count();
        let active_label = self.active_song_id.as_deref().unwrap_or("无");
        let target_label = self.armed.target_song_id.as_deref().unwrap_or("无");
        format!(
            "曲目总数={} 映射总数={} 就绪槽位={} 失败槽位={} 当前曲目={} 待命阶段={} 待命目标={}",
            self.songs.len(),
            self.bindings.len(),
            ready_count,
            failed_count,
            active_label,
            self.armed.phase.label_zh(),
            target_label
        )
    }

    pub fn active_channels(&self) -> BTreeSet<u8> {
        self.songs.values().map(|s| s.binding.channel).collect()
    }

    fn handle_program_change(
        &mut self,
        timestamp_ms: u64,
        binding: MidiBankProgram,
        transport: &TransportSnapshot,
    ) -> Result<JumpOutcome, SongJumpArmError> {
        if let Some(prev_ts) = self.last_pc_timestamp_ms
            && timestamp_ms.saturating_sub(prev_ts) < u64::from(self.config.debounce_window_ms)
        {
            match self.config.debounce_strategy {
                DebounceStrategy::LockoutWindow => {
                    self.push_audit(
                        timestamp_ms,
                        JumpOutcome::Debounced,
                        None,
                        Some(binding),
                        "处于防抖锁闭窗口内，忽略此次 Program Change".to_string(),
                    );
                    return Ok(JumpOutcome::Debounced);
                }
                DebounceStrategy::DropDuplicates => {
                    if self.last_accepted_binding == Some(binding) {
                        self.push_audit(
                            timestamp_ms,
                            JumpOutcome::Debounced,
                            None,
                            Some(binding),
                            "防抖窗口内收到重复 Program Change，已丢弃".to_string(),
                        );
                        return Ok(JumpOutcome::Debounced);
                    }
                }
                DebounceStrategy::LastWinsCoalesce => {}
            }
        }
        let key = binding.to_binding_key(self.config.bank_mode, self.config.channel_filter);
        let song_id = match self.bindings.get(&key) {
            Some(id) => id.clone(),
            None => {
                self.push_audit(
                    timestamp_ms,
                    JumpOutcome::Ignored,
                    None,
                    Some(binding),
                    format!(
                        "未匹配到曲目映射：通道={} 库={}/{} 音色={}",
                        binding.channel, binding.bank_msb, binding.bank_lsb, binding.program
                    ),
                );
                return Ok(JumpOutcome::Ignored);
            }
        };
        let spec = match self.songs.get(&song_id) {
            Some(item) => item.clone(),
            None => return Err(SongJumpArmError::SongNotFound { song_id }),
        };
        self.last_pc_timestamp_ms = Some(timestamp_ms);
        self.last_accepted_binding = Some(binding);
        if spec.safe_reentry_locked {
            self.armed.phase = JumpArmPhase::Blocked;
            self.armed.target_song_id = Some(spec.song_id.clone());
            self.armed.triggered_by = Some(binding);
            self.armed.last_reason_zh = "目标曲目处于安全锁止状态，拒绝跳转".to_string();
            self.push_audit(
                timestamp_ms,
                JumpOutcome::Rejected,
                Some(spec.song_id.clone()),
                Some(binding),
                "目标曲目已安全锁止，拒绝响应 Program Change".to_string(),
            );
            return Err(SongJumpArmError::TransitionRejectedLocked {
                song_id: spec.song_id,
            });
        }
        let slot_state = self.preload_slot_state(&spec.song_id);
        let (scheduled_bar, scheduled_beat) = compute_quantized_boundary(
            spec.transition_mode,
            transport,
            self.config.allow_immediate_when_stopped,
        );
        let crossfade_samples =
            crossfade_ms_to_samples(spec.crossfade_ms, self.config.sample_rate_hz);
        let expires_at_ms =
            Some(timestamp_ms.saturating_add(u64::from(self.config.arm_timeout_ms)));
        let (phase, outcome, detail_zh) = match slot_state {
            PreloadSlotState::Failed { code } => (
                JumpArmPhase::Blocked,
                JumpOutcome::Rejected,
                format!("目标曲目预载失败（错误码={code}），阻止进入待命"),
            ),
            PreloadSlotState::Ready | PreloadSlotState::Active => {
                if self.config.confirmation_policy == ArmConfirmationPolicy::DirectJump {
                    if spec.transition_mode == JumpTransitionMode::ManualArmOnly {
                        (
                            JumpArmPhase::AwaitingConfirm,
                            JumpOutcome::ArmedPendingConfirm,
                            "曲目设为仅手动待命，已预载就绪等待人工确认".to_string(),
                        )
                    } else {
                        (
                            JumpArmPhase::ArmedReady,
                            JumpOutcome::ArmedReady,
                            format!(
                                "目标曲目已就绪并待命，切换模式：{}",
                                spec.transition_mode.label_zh()
                            ),
                        )
                    }
                } else {
                    (
                        JumpArmPhase::AwaitingConfirm,
                        JumpOutcome::ArmedPendingConfirm,
                        "策略要求人工确认，已进入待确认待命状态".to_string(),
                    )
                }
            }
            PreloadSlotState::Empty
            | PreloadSlotState::Preloading { .. }
            | PreloadSlotState::Cooldown => {
                self.ensure_preload_slot_capacity(&spec.song_id)?;
                if matches!(
                    slot_state,
                    PreloadSlotState::Empty | PreloadSlotState::Cooldown
                ) {
                    self.preload_slots.insert(
                        spec.song_id.clone(),
                        PreloadSlotState::Preloading {
                            progress_permille: 0,
                        },
                    );
                }
                (
                    JumpArmPhase::PreloadingTarget,
                    JumpOutcome::PreloadingStarted,
                    "目标曲目尚未就绪，已自动启动预载并保留待命意图".to_string(),
                )
            }
        };
        let next_preload_state = self.preload_slot_state(&spec.song_id);
        self.armed = ArmedJumpState {
            phase,
            target_song_id: Some(spec.song_id.clone()),
            source_song_id: self.active_song_id.clone(),
            triggered_by: Some(binding),
            armed_at_ms: timestamp_ms,
            expires_at_ms,
            scheduled_bar,
            scheduled_beat,
            transition_mode: spec.transition_mode,
            crossfade_ms: spec.crossfade_ms,
            crossfade_samples,
            preload_state: next_preload_state,
            last_reason_zh: detail_zh.clone(),
        };
        self.push_audit(
            timestamp_ms,
            outcome,
            Some(spec.song_id),
            Some(binding),
            detail_zh,
        );
        Ok(outcome)
    }

    fn commit_armed_internal(
        &mut self,
        timestamp_ms: u64,
        target_id: &str,
    ) -> JumpTransitionIntent {
        let source_song_id = self.active_song_id.clone();
        if let Some(prev) = source_song_id.clone()
            && prev != target_id
            && self.preload_slots.get(&prev) == Some(&PreloadSlotState::Active)
        {
            self.preload_slots.insert(prev, PreloadSlotState::Cooldown);
        }
        self.preload_slots
            .insert(target_id.to_string(), PreloadSlotState::Active);
        self.active_song_id = Some(target_id.to_string());
        let intent = JumpTransitionIntent {
            song_id: target_id.to_string(),
            source_song_id,
            crossfade_ms: self.armed.crossfade_ms,
            crossfade_samples: self.armed.crossfade_samples,
            transition_mode: self.armed.transition_mode,
            scheduled_bar: self.armed.scheduled_bar,
            scheduled_beat: self.armed.scheduled_beat,
        };
        let binding = self.armed.triggered_by;
        self.armed.phase = JumpArmPhase::Committed;
        self.armed.target_song_id = None;
        self.armed.expires_at_ms = None;
        self.armed.preload_state = PreloadSlotState::Active;
        self.armed.last_reason_zh = format!("已提交跳转至曲目：{target_id}");
        self.push_audit(
            timestamp_ms,
            JumpOutcome::Committed,
            Some(target_id.to_string()),
            binding,
            format!(
                "已提交跳转至 {target_id}，交叉淡化={}ms（{} 采样点）",
                intent.crossfade_ms, intent.crossfade_samples
            ),
        );
        intent
    }

    fn expire_armed_internal(&mut self, now_ms: u64) {
        let song_id = self.armed.target_song_id.clone();
        let binding = self.armed.triggered_by;
        self.armed = ArmedJumpState::idle();
        self.armed.phase = JumpArmPhase::Disarmed;
        self.armed.last_reason_zh = "待命窗口超时，已自动撤除".to_string();
        self.push_audit(
            now_ms,
            JumpOutcome::Expired,
            song_id,
            binding,
            "待命超时，已自动解除目标曲目待命".to_string(),
        );
    }

    fn ensure_preload_slot_capacity(&mut self, song_id: &str) -> Result<(), SongJumpArmError> {
        if self.preload_slots.contains_key(song_id) {
            return Ok(());
        }
        if self.preload_slots.len() < self.config.max_preload_slots {
            return Ok(());
        }
        let evict_candidate = self
            .preload_slots
            .iter()
            .find(|(id, state)| {
                id.as_str() != song_id
                    && Some(id.as_str()) != self.active_song_id.as_deref()
                    && Some(id.as_str()) != self.armed.target_song_id.as_deref()
                    && matches!(state, PreloadSlotState::Cooldown | PreloadSlotState::Empty)
            })
            .map(|(id, _)| id.clone());
        if let Some(evict_id) = evict_candidate {
            self.preload_slots.remove(&evict_id);
            Ok(())
        } else {
            Err(SongJumpArmError::PreloadSlotCapacityExceeded {
                max_slots: self.config.max_preload_slots,
            })
        }
    }

    fn record_timestamp(&mut self, timestamp_ms: u64) -> Result<(), SongJumpArmError> {
        if let Some(prev) = self.last_timestamp_ms
            && timestamp_ms < prev
        {
            return Err(SongJumpArmError::TimestampMonotonicityViolation {
                previous_ms: prev,
                incoming_ms: timestamp_ms,
            });
        }
        self.last_timestamp_ms = Some(timestamp_ms);
        Ok(())
    }

    fn push_audit(
        &mut self,
        timestamp_ms: u64,
        outcome: JumpOutcome,
        song_id: Option<String>,
        binding: Option<MidiBankProgram>,
        detail_zh: String,
    ) {
        let sequence = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        if self.audit_log.len() >= self.config.audit_capacity {
            self.audit_log.pop_front();
        }
        self.audit_log.push_back(JumpAuditEvent {
            sequence,
            timestamp_ms,
            outcome,
            song_id,
            binding,
            detail_zh,
        });
    }
}

pub fn validate_midi_channel(channel: u8) -> Result<(), SongJumpArmError> {
    if channel > MAX_MIDI_CHANNEL {
        Err(SongJumpArmError::InvalidMidiChannel { channel })
    } else {
        Ok(())
    }
}

pub fn validate_data_byte(field: &'static str, value: u8) -> Result<(), SongJumpArmError> {
    if value > MAX_MIDI_DATA_BYTE {
        Err(SongJumpArmError::InvalidDataByte { field, value })
    } else {
        Ok(())
    }
}

pub fn crossfade_ms_to_samples(crossfade_ms: u32, sample_rate_hz: u32) -> u64 {
    let numer = u64::from(crossfade_ms).saturating_mul(u64::from(sample_rate_hz));
    numer / 1_000
}

pub fn compute_quantized_boundary(
    mode: JumpTransitionMode,
    transport: &TransportSnapshot,
    allow_immediate_when_stopped: bool,
) -> (Option<u64>, Option<u8>) {
    if !transport.playing && allow_immediate_when_stopped {
        return (None, None);
    }
    match mode {
        JumpTransitionMode::Immediate | JumpTransitionMode::ManualArmOnly => (None, None),
        JumpTransitionMode::BarQuantized => (Some(transport.bar_index.saturating_add(1)), Some(0)),
        JumpTransitionMode::BeatQuantized => (
            Some(transport.bar_index),
            Some(transport.beat_in_bar.saturating_add(1)),
        ),
        JumpTransitionMode::EndOfSection | JumpTransitionMode::EndOfSong => (None, None),
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
