use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct TrackId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct RegionId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct TakeId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct SessionId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct SnapshotId(pub u64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash, Default)]
pub struct SampleFrame(pub u64);

impl SampleFrame {
    pub fn as_u64(self) -> u64 {
        self.0
    }

    pub fn saturating_add(self, rhs: u64) -> Self {
        Self(self.0.saturating_add(rhs))
    }

    pub fn saturating_sub(self, rhs: u64) -> Self {
        Self(self.0.saturating_sub(rhs))
    }

    pub fn checked_add(self, rhs: u64) -> Option<Self> {
        self.0.checked_add(rhs).map(Self)
    }

    pub fn checked_sub(self, rhs: u64) -> Option<Self> {
        self.0.checked_sub(rhs).map(Self)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct SampleRange {
    pub start: SampleFrame,
    pub end: SampleFrame,
}

impl SampleRange {
    pub fn new(start: SampleFrame, end: SampleFrame) -> SpecResult<Self> {
        if end.0 <= start.0 {
            return Err(SpecError::InvalidRange {
                start: start.0,
                end: end.0,
            });
        }
        Ok(Self { start, end })
    }

    pub fn len(self) -> u64 {
        self.end.0.saturating_sub(self.start.0)
    }

    pub fn is_empty(self) -> bool {
        self.end.0 <= self.start.0
    }

    pub fn contains(self, pos: SampleFrame) -> bool {
        pos.0 >= self.start.0 && pos.0 < self.end.0
    }

    pub fn contains_inclusive_end(self, pos: SampleFrame) -> bool {
        pos.0 >= self.start.0 && pos.0 <= self.end.0
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.start.0 < other.end.0 && other.start.0 < self.end.0
    }

    pub fn intersection(self, other: Self) -> Option<Self> {
        let s = self.start.0.max(other.start.0);
        let e = self.end.0.min(other.end.0);
        if e > s {
            Some(Self {
                start: SampleFrame(s),
                end: SampleFrame(e),
            })
        } else {
            None
        }
    }

    pub fn shift_left(self, delta: u64) -> Self {
        let len = self.len();
        let s = self.start.0.saturating_sub(delta);
        Self {
            start: SampleFrame(s),
            end: SampleFrame(s.saturating_add(len)),
        }
    }

    pub fn shift_right(self, delta: u64) -> Self {
        let s = self.start.0.saturating_add(delta);
        let e = self.end.0.saturating_add(delta);
        Self {
            start: SampleFrame(s),
            end: SampleFrame(e),
        }
    }

    pub fn clamp_to(self, bounds: Self) -> Option<Self> {
        self.intersection(bounds)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> SpecResult<Self> {
        if numerator == 0 || numerator > 64 {
            return Err(SpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_denom {
            return Err(SpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn quarter_notes_per_bar(self) -> f64 {
        (self.numerator as f64) * 4.0 / (self.denominator as f64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoSpec {
    pub bpm: f64,
    pub time_sig: TimeSignature,
}

impl TempoSpec {
    pub fn new(bpm: f64, time_sig: TimeSignature) -> SpecResult<Self> {
        if !bpm.is_finite() || !(20.0..=400.0).contains(&bpm) {
            return Err(SpecError::InvalidTempo { bpm });
        }
        Ok(Self { bpm, time_sig })
    }

    pub fn samples_per_bar(self, sample_rate: SampleRateHz) -> SpecResult<u64> {
        let sr = sample_rate.validate()?;
        let seconds_per_quarter = 60.0 / self.bpm;
        let seconds_per_bar = seconds_per_quarter * self.time_sig.quarter_notes_per_bar();
        let samples = (seconds_per_bar * (sr as f64)).round();
        if !samples.is_finite() || samples < 1.0 {
            return Err(SpecError::ArithmeticOverflow {
                context: String::from("每小节采样数计算"),
            });
        }
        Ok(samples as u64)
    }

    pub fn samples_per_beat(self, sample_rate: SampleRateHz) -> SpecResult<u64> {
        let sr = sample_rate.validate()?;
        let quarter_scale = 4.0 / (self.time_sig.denominator as f64);
        let seconds_per_beat = (60.0 / self.bpm) * quarter_scale;
        let samples = (seconds_per_beat * (sr as f64)).round();
        if !samples.is_finite() || samples < 1.0 {
            return Err(SpecError::ArithmeticOverflow {
                context: String::from("每拍采样数计算"),
            });
        }
        Ok(samples as u64)
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct SampleRateHz(pub u32);

impl SampleRateHz {
    pub fn validate(self) -> SpecResult<u32> {
        if !(8_000..=384_000).contains(&self.0) {
            return Err(SpecError::InvalidSampleRate { hz: self.0 });
        }
        Ok(self.0)
    }

    pub fn is_standard(self) -> bool {
        matches!(
            self.0,
            44_100 | 48_000 | 88_200 | 96_000 | 176_400 | 192_000
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct BeatPosition {
    pub bar: u32,
    pub beat: u32,
    pub tick: u32,
}

impl BeatPosition {
    pub fn new(bar: u32, beat: u32, tick: u32, time_sig: TimeSignature) -> SpecResult<Self> {
        if bar == 0 || beat == 0 || beat > (time_sig.numerator as u32) || tick >= 960 {
            return Err(SpecError::InvalidBeatPosition { bar, beat, tick });
        }
        Ok(Self { bar, beat, tick })
    }

    pub fn to_sample_frame(
        self,
        tempo: TempoSpec,
        sample_rate: SampleRateHz,
    ) -> SpecResult<SampleFrame> {
        let spb_bar = tempo.samples_per_bar(sample_rate)?;
        let spb_beat = tempo.samples_per_beat(sample_rate)?;
        let bar_offset = (self.bar.saturating_sub(1) as u64).saturating_mul(spb_bar);
        let beat_offset = (self.beat.saturating_sub(1) as u64).saturating_mul(spb_beat);
        let tick_offset = ((self.tick as f64) / 960.0 * (spb_beat as f64)).round() as u64;
        Ok(SampleFrame(
            bar_offset
                .saturating_add(beat_offset)
                .saturating_add(tick_offset),
        ))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransportState {
    Stopped,
    CountIn,
    PreRoll,
    Playing,
    PunchArmed,
    Recording,
    PostRoll,
    Paused,
}

impl TransportState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stopped => "已停止",
            Self::CountIn => "预备拍中",
            Self::PreRoll => "预卷中",
            Self::Playing => "播放中",
            Self::PunchArmed => "穿插待命",
            Self::Recording => "录音中",
            Self::PostRoll => "后卷中",
            Self::Paused => "已暂停",
        }
    }

    pub fn is_rolling(self) -> bool {
        !matches!(self, Self::Stopped | Self::Paused)
    }

    pub fn is_capturing(self) -> bool {
        matches!(self, Self::Recording)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PunchMode {
    Manual,
    AutoRange,
    QuickPunch,
    OnTheFly,
}

impl PunchMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Manual => "手动穿插",
            Self::AutoRange => "自动区间穿插",
            Self::QuickPunch => "快速穿插",
            Self::OnTheFly => "即时动态穿插",
        }
    }

    pub fn requires_range(self) -> bool {
        matches!(self, Self::AutoRange)
    }

    pub fn keeps_preroll_buffer(self) -> bool {
        matches!(self, Self::AutoRange | Self::QuickPunch | Self::OnTheFly)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoopRecordMode {
    NonDestructiveTakes,
    DestructiveOverwrite,
    ReplaceRange,
    SoundOnSoundOverdub,
    SmartCompLane,
}

impl LoopRecordMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NonDestructiveTakes => "非破坏多轨Take",
            Self::DestructiveOverwrite => "破坏性循环覆盖",
            Self::ReplaceRange => "区间替换录制",
            Self::SoundOnSoundOverdub => "叠录保留",
            Self::SmartCompLane => "智能分道编排",
        }
    }

    pub fn is_destructive(self) -> bool {
        matches!(self, Self::DestructiveOverwrite | Self::ReplaceRange)
    }

    pub fn stacks_takes(self) -> bool {
        matches!(
            self,
            Self::NonDestructiveTakes | Self::SoundOnSoundOverdub | Self::SmartCompLane
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputMonitorMode {
    Off,
    AlwaysOn,
    AutoInput,
    TapeMachineStyle,
}

impl InputMonitorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭监听",
            Self::AlwaysOn => "始终监听输入",
            Self::AutoInput => "自动输入切换",
            Self::TapeMachineStyle => "磁带机监听模式",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MonitorSignalSource {
    Muted,
    LiveInput,
    TimelinePlayback,
    BlendedCue,
}

impl MonitorSignalSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Muted => "静音",
            Self::LiveInput => "实时输入",
            Self::TimelinePlayback => "时间线回放",
            Self::BlendedCue => "混合返听",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Logarithmic,
    Exponential,
}

impl CrossfadeCurve {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::EqualPower => "等功率",
            Self::SCurve => "S型曲线",
            Self::Logarithmic => "对数曲线",
            Self::Exponential => "指数曲线",
        }
    }

    pub fn evaluate(self, t: f64) -> f64 {
        let x = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => x,
            Self::EqualPower => (x * core::f64::consts::FRAC_PI_2).sin(),
            Self::SCurve => x * x * (3.0 - 2.0 * x),
            Self::Logarithmic => ((1.0 + 9.0 * x).ln()) / (10.0_f64.ln()),
            Self::Exponential => (10.0_f64.powf(x) - 1.0) / 9.0,
        }
    }

    pub fn evaluate_pair(self, t: f64) -> (f64, f64) {
        let x = t.clamp(0.0, 1.0);
        match self {
            Self::EqualPower => {
                let angle = x * core::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            _ => {
                let fade_in = self.evaluate(x);
                let fade_out = 1.0 - fade_in;
                (fade_out, fade_in)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BufferOverflowPolicy {
    DropOldest,
    HoldAndWarn,
    AbortCapture,
    ExpandEmergency,
}

impl BufferOverflowPolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DropOldest => "丢弃最旧采样",
            Self::HoldAndWarn => "保留并告警",
            Self::AbortCapture => "中止录音",
            Self::ExpandEmergency => "应急扩容缓冲",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DestructivePolicy {
    Forbid,
    AllowWithSnapshot,
    AllowDirect,
}

impl DestructivePolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Forbid => "禁止破坏性覆盖",
            Self::AllowWithSnapshot => "允许覆盖并保留快照",
            Self::AllowDirect => "允许直接覆盖",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PunchTransitionPhase {
    Idle,
    ApproachingPreRoll,
    InPreRoll,
    CrossfadingIn,
    ActiveCapture,
    CrossfadingOut,
    InPostRoll,
    Finalized,
}

impl PunchTransitionPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::ApproachingPreRoll => "接近预卷",
            Self::InPreRoll => "预卷阶段",
            Self::CrossfadingIn => "淡入切入",
            Self::ActiveCapture => "持续录入",
            Self::CrossfadingOut => "淡出切出",
            Self::InPostRoll => "后卷阶段",
            Self::Finalized => "已定稿",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CaptureFailureReason {
    BufferUnderrun,
    BufferOverrun,
    DiskSlow,
    ClockDrift,
    TrackDisarmed,
    CancelledByUser,
}

impl CaptureFailureReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BufferUnderrun => "缓冲区欠载",
            Self::BufferOverrun => "缓冲区溢出",
            Self::DiskSlow => "磁盘写入过慢",
            Self::ClockDrift => "时钟漂移超限",
            Self::TrackDisarmed => "轨道已取消预备录音",
            Self::CancelledByUser => "用户手动取消",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PunchEventKind {
    CountInStarted,
    PreRollEntered,
    AutoInputSwitchedToInput,
    PunchInTriggered,
    LoopWrapped,
    PunchOutTriggered,
    PostRollEntered,
    AutoInputSwitchedToPlayback,
    TakeCommitted,
    DestructiveSnapshotSaved,
    DestructiveRangeOverwritten,
    BufferOverflowDetected,
    CaptureFinalized,
    CaptureAborted,
    ManualUndoRestored,
}

impl PunchEventKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CountInStarted => "预备拍启动",
            Self::PreRollEntered => "进入预卷",
            Self::AutoInputSwitchedToInput => "自动切换为输入监听",
            Self::PunchInTriggered => "触发穿插切入",
            Self::LoopWrapped => "循环回绕换轮",
            Self::PunchOutTriggered => "触发穿插切出",
            Self::PostRollEntered => "进入后卷",
            Self::AutoInputSwitchedToPlayback => "自动切换为回放监听",
            Self::TakeCommitted => "Take已提交",
            Self::DestructiveSnapshotSaved => "破坏性快照已保存",
            Self::DestructiveRangeOverwritten => "区间已覆盖写入",
            Self::BufferOverflowDetected => "检测到预卷缓冲溢出",
            Self::CaptureFinalized => "录制流程已完成",
            Self::CaptureAborted => "录制流程已中止",
            Self::ManualUndoRestored => "已从快照撤销恢复",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum SpecError {
    InvalidSampleRate { hz: u32 },
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    InvalidTempo { bpm: f64 },
    InvalidBeatPosition { bar: u32, beat: u32, tick: u32 },
    InvalidRange { start: u64, end: u64 },
    InvalidBlockSize { block_size: u32 },
    InvalidChannelCount { channels: u16 },
    InvalidBitDepth { bit_depth: u16 },
    InvalidBufferCapacity { capacity: usize },
    InvalidGainDb { db: f64 },
    InvalidRatio { field: String, value: f64 },
    InvalidCrossfadeLength { fade_samples: u64, range_len: u64 },
    InvalidStateTransition { from: String, action: String },
    TrackNotFound { track_id: u64 },
    TrackAlreadyExists { track_id: u64 },
    TrackNotArmed { track_id: u64 },
    NoArmedTracks,
    PunchRangeDisabled,
    LoopDisabled,
    DestructiveForbidden { mode: String },
    BufferOverflowAbort { track_id: u64, dropped: usize },
    EmptySnapshotStack,
    SnapshotNotFound { snapshot_id: u64 },
    RegionLocked { region_id: u64 },
    CompSelectionOverlap { track_id: u64 },
    CompTakeNotFound { take_id: u64 },
    ArithmeticOverflow { context: String },
    LatencyExceedsPreRoll { latency: u64, preroll: u64 },
}

impl SpecError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate { .. } => "E_SAMPLE_RATE",
            Self::InvalidTimeSignature { .. } => "E_TIME_SIG",
            Self::InvalidTempo { .. } => "E_TEMPO",
            Self::InvalidBeatPosition { .. } => "E_BEAT_POS",
            Self::InvalidRange { .. } => "E_RANGE",
            Self::InvalidBlockSize { .. } => "E_BLOCK_SIZE",
            Self::InvalidChannelCount { .. } => "E_CHANNELS",
            Self::InvalidBitDepth { .. } => "E_BIT_DEPTH",
            Self::InvalidBufferCapacity { .. } => "E_BUFFER_CAP",
            Self::InvalidGainDb { .. } => "E_GAIN_DB",
            Self::InvalidRatio { .. } => "E_RATIO",
            Self::InvalidCrossfadeLength { .. } => "E_CROSSFADE",
            Self::InvalidStateTransition { .. } => "E_STATE_TRANSITION",
            Self::TrackNotFound { .. } => "E_TRACK_NOT_FOUND",
            Self::TrackAlreadyExists { .. } => "E_TRACK_EXISTS",
            Self::TrackNotArmed { .. } => "E_TRACK_NOT_ARMED",
            Self::NoArmedTracks => "E_NO_ARMED_TRACKS",
            Self::PunchRangeDisabled => "E_PUNCH_DISABLED",
            Self::LoopDisabled => "E_LOOP_DISABLED",
            Self::DestructiveForbidden { .. } => "E_DESTRUCTIVE_FORBIDDEN",
            Self::BufferOverflowAbort { .. } => "E_BUFFER_OVERFLOW_ABORT",
            Self::EmptySnapshotStack => "E_EMPTY_SNAPSHOT_STACK",
            Self::SnapshotNotFound { .. } => "E_SNAPSHOT_NOT_FOUND",
            Self::RegionLocked { .. } => "E_REGION_LOCKED",
            Self::CompSelectionOverlap { .. } => "E_COMP_OVERLAP",
            Self::CompTakeNotFound { .. } => "E_COMP_TAKE_NOT_FOUND",
            Self::ArithmeticOverflow { .. } => "E_OVERFLOW",
            Self::LatencyExceedsPreRoll { .. } => "E_LATENCY_GT_PREROLL",
        }
    }

    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSampleRate { hz } => {
                format!("采样率 {} Hz 超出允许范围（8000..=384000）", hz)
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                format!(
                    "拍号 {}/{} 无效，分子需在 1..=64 且分母为 2 的幂",
                    numerator, denominator
                )
            }
            Self::InvalidTempo { bpm } => {
                format!("速度 {:.2} BPM 无效，需在 20.0..=400.0 之间", bpm)
            }
            Self::InvalidBeatPosition { bar, beat, tick } => {
                format!("节拍位置 {}:{}:{} 超出拍号范围", bar, beat, tick)
            }
            Self::InvalidRange { start, end } => {
                format!("采样区间 [{}..{}) 无效，结束点必须大于起始点", start, end)
            }
            Self::InvalidBlockSize { block_size } => {
                format!(
                    "音频块大小 {} 无效，需为 16..=8192 范围内的 2 的幂",
                    block_size
                )
            }
            Self::InvalidChannelCount { channels } => {
                format!("声道数 {} 无效，需在 1..=64 之间", channels)
            }
            Self::InvalidBitDepth { bit_depth } => {
                format!("位深 {} 不受支持，仅支持 16/24/32", bit_depth)
            }
            Self::InvalidBufferCapacity { capacity } => {
                format!("预卷环形缓冲区容量 {} 无效，必须大于 0", capacity)
            }
            Self::InvalidGainDb { db } => {
                format!("增益值 {:.2} dB 无效，需在 -120.0..=24.0 之间", db)
            }
            Self::InvalidRatio { field, value } => {
                format!(
                    "比例参数 {} 的取值 {:.3} 无效，需在 0.0..=1.0 之间",
                    field, value
                )
            }
            Self::InvalidCrossfadeLength {
                fade_samples,
                range_len,
            } => {
                format!(
                    "交叉淡变长度 {} 采样过长，超出区间长度 {} 的一半",
                    fade_samples, range_len
                )
            }
            Self::InvalidStateTransition { from, action } => {
                format!("当前状态「{}」不允许执行操作「{}」", from, action)
            }
            Self::TrackNotFound { track_id } => {
                format!("未找到编号为 {} 的轨道", track_id)
            }
            Self::TrackAlreadyExists { track_id } => {
                format!("编号为 {} 的轨道已存在", track_id)
            }
            Self::TrackNotArmed { track_id } => {
                format!("轨道 {} 未开启录音预备状态", track_id)
            }
            Self::NoArmedTracks => String::from("当前没有任何已预备录音的轨道"),
            Self::PunchRangeDisabled => String::from("自动穿插区间尚未启用"),
            Self::LoopDisabled => String::from("循环录制尚未启用"),
            Self::DestructiveForbidden { mode } => {
                format!("当前策略禁止以「{}」模式执行破坏性覆盖录制", mode)
            }
            Self::BufferOverflowAbort { track_id, dropped } => {
                format!(
                    "轨道 {} 预卷缓冲区溢出并丢弃 {} 采样，已按策略中止录音",
                    track_id, dropped
                )
            }
            Self::EmptySnapshotStack => String::from("没有可供撤销的破坏性录音快照"),
            Self::SnapshotNotFound { snapshot_id } => {
                format!("未找到编号为 {} 的录音快照", snapshot_id)
            }
            Self::RegionLocked { region_id } => {
                format!("音频片段 {} 已锁定，无法执行覆盖或拆分", region_id)
            }
            Self::CompSelectionOverlap { track_id } => {
                format!("轨道 {} 的分道选区存在时间重叠，无法拼装", track_id)
            }
            Self::CompTakeNotFound { take_id } => {
                format!("未找到用于拼装的 Take {}", take_id)
            }
            Self::ArithmeticOverflow { context } => {
                format!("计算「{}」时发生数值异常", context)
            }
            Self::LatencyExceedsPreRoll { latency, preroll } => {
                format!(
                    "总延迟补偿 {} 采样大于当前有效预卷长度 {} 采样，建议加长预卷",
                    latency, preroll
                )
            }
        }
    }
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] {}", self.code(), self.message_zh())
    }
}

pub type SpecResult<T> = Result<T, SpecError>;

#[derive(Clone, Debug, PartialEq)]
pub struct PreRollConfig {
    pub enabled: bool,
    pub duration_bars: u32,
    pub extra_samples: u64,
    pub count_in_bars: u32,
    pub count_in_clicks: bool,
    pub ring_buffer_samples: usize,
    pub overflow_policy: BufferOverflowPolicy,
    pub allow_preroll_backfill: bool,
}

impl PreRollConfig {
    pub fn default_spec() -> Self {
        Self {
            enabled: true,
            duration_bars: 1,
            extra_samples: 0,
            count_in_bars: 1,
            count_in_clicks: true,
            ring_buffer_samples: 192_000,
            overflow_policy: BufferOverflowPolicy::DropOldest,
            allow_preroll_backfill: true,
        }
    }

    pub fn validate(&self) -> SpecResult<()> {
        if self.enabled && self.ring_buffer_samples == 0 {
            return Err(SpecError::InvalidBufferCapacity {
                capacity: self.ring_buffer_samples,
            });
        }
        Ok(())
    }

    pub fn effective_samples(
        &self,
        tempo: TempoSpec,
        sample_rate: SampleRateHz,
    ) -> SpecResult<u64> {
        if !self.enabled {
            return Ok(0);
        }
        let spb = tempo.samples_per_bar(sample_rate)?;
        Ok((self.duration_bars as u64)
            .saturating_mul(spb)
            .saturating_add(self.extra_samples))
    }

    pub fn count_in_samples(&self, tempo: TempoSpec, sample_rate: SampleRateHz) -> SpecResult<u64> {
        if self.count_in_bars == 0 {
            return Ok(0);
        }
        let spb = tempo.samples_per_bar(sample_rate)?;
        Ok((self.count_in_bars as u64).saturating_mul(spb))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PostRollConfig {
    pub enabled: bool,
    pub duration_bars: u32,
    pub extra_samples: u64,
    pub keep_tail_samples: bool,
    pub auto_stop_after_post_roll: bool,
}

impl PostRollConfig {
    pub fn default_spec() -> Self {
        Self {
            enabled: true,
            duration_bars: 1,
            extra_samples: 0,
            keep_tail_samples: true,
            auto_stop_after_post_roll: true,
        }
    }

    pub fn effective_samples(
        &self,
        tempo: TempoSpec,
        sample_rate: SampleRateHz,
    ) -> SpecResult<u64> {
        if !self.enabled {
            return Ok(0);
        }
        let spb = tempo.samples_per_bar(sample_rate)?;
        Ok((self.duration_bars as u64)
            .saturating_mul(spb)
            .saturating_add(self.extra_samples))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PunchRangeSpec {
    pub enabled: bool,
    pub range: SampleRange,
    pub guard_margin_samples: u64,
    pub crossfade_in_samples: u64,
    pub crossfade_out_samples: u64,
    pub crossfade_curve: CrossfadeCurve,
    pub snap_to_zero_crossing: bool,
    pub zero_crossing_window: usize,
}

impl PunchRangeSpec {
    pub fn new(range: SampleRange) -> Self {
        Self {
            enabled: true,
            range,
            guard_margin_samples: 128,
            crossfade_in_samples: 256,
            crossfade_out_samples: 256,
            crossfade_curve: CrossfadeCurve::EqualPower,
            snap_to_zero_crossing: true,
            zero_crossing_window: 128,
        }
    }

    pub fn validate(&self) -> SpecResult<()> {
        let len = self.range.len();
        if len == 0 {
            return Err(SpecError::InvalidRange {
                start: self.range.start.0,
                end: self.range.end.0,
            });
        }
        let half = len / 2;
        if self.crossfade_in_samples > half {
            return Err(SpecError::InvalidCrossfadeLength {
                fade_samples: self.crossfade_in_samples,
                range_len: len,
            });
        }
        if self.crossfade_out_samples > half {
            return Err(SpecError::InvalidCrossfadeLength {
                fade_samples: self.crossfade_out_samples,
                range_len: len,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LoopCycleSpec {
    pub enabled: bool,
    pub range: SampleRange,
    pub record_mode: LoopRecordMode,
    pub destructive_policy: DestructivePolicy,
    pub max_passes: u32,
    pub auto_mute_prior_takes: bool,
    pub preserve_preroll_on_wrap: bool,
    pub wrap_crossfade_samples: u64,
    pub discard_short_tail_ratio: f64,
}

impl LoopCycleSpec {
    pub fn new(range: SampleRange) -> Self {
        Self {
            enabled: true,
            range,
            record_mode: LoopRecordMode::NonDestructiveTakes,
            destructive_policy: DestructivePolicy::AllowWithSnapshot,
            max_passes: 8,
            auto_mute_prior_takes: true,
            preserve_preroll_on_wrap: false,
            wrap_crossfade_samples: 128,
            discard_short_tail_ratio: 0.15,
        }
    }

    pub fn validate(&self) -> SpecResult<()> {
        let len = self.range.len();
        if len == 0 {
            return Err(SpecError::InvalidRange {
                start: self.range.start.0,
                end: self.range.end.0,
            });
        }
        if !self.discard_short_tail_ratio.is_finite()
            || !(0.0..=1.0).contains(&self.discard_short_tail_ratio)
        {
            return Err(SpecError::InvalidRatio {
                field: String::from("discard_short_tail_ratio"),
                value: self.discard_short_tail_ratio,
            });
        }
        if self.wrap_crossfade_samples > len / 2 {
            return Err(SpecError::InvalidCrossfadeLength {
                fade_samples: self.wrap_crossfade_samples,
                range_len: len,
            });
        }
        if self.enabled
            && self.record_mode.is_destructive()
            && self.destructive_policy == DestructivePolicy::Forbid
        {
            return Err(SpecError::DestructiveForbidden {
                mode: String::from(self.record_mode.label_zh()),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LatencyCompensationSpec {
    pub input_latency_samples: u64,
    pub round_trip_latency_samples: u64,
    pub plugin_pdc_samples: u64,
    pub auto_compensate_punch_boundaries: bool,
    pub alignment_tolerance_samples: u64,
}

impl LatencyCompensationSpec {
    pub fn default_spec() -> Self {
        Self {
            input_latency_samples: 64,
            round_trip_latency_samples: 128,
            plugin_pdc_samples: 0,
            auto_compensate_punch_boundaries: true,
            alignment_tolerance_samples: 8,
        }
    }

    pub fn total_compensation_samples(&self) -> u64 {
        if !self.auto_compensate_punch_boundaries {
            return 0;
        }
        self.round_trip_latency_samples
            .saturating_add(self.plugin_pdc_samples)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MonitoringSpec {
    pub mode: InputMonitorMode,
    pub auto_mute_existing_during_punch: bool,
    pub cue_mix_gain_db: f64,
    pub dim_amount_db: f64,
    pub prevent_feedback_guard: bool,
}

impl MonitoringSpec {
    pub fn default_spec() -> Self {
        Self {
            mode: InputMonitorMode::AutoInput,
            auto_mute_existing_during_punch: true,
            cue_mix_gain_db: 0.0,
            dim_amount_db: -6.0,
            prevent_feedback_guard: true,
        }
    }

    pub fn validate(&self) -> SpecResult<()> {
        if !self.cue_mix_gain_db.is_finite() || !(-120.0..=24.0).contains(&self.cue_mix_gain_db) {
            return Err(SpecError::InvalidGainDb {
                db: self.cue_mix_gain_db,
            });
        }
        if !self.dim_amount_db.is_finite() || !(-120.0..=0.0).contains(&self.dim_amount_db) {
            return Err(SpecError::InvalidGainDb {
                db: self.dim_amount_db,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SessionConfig {
    pub sample_rate: SampleRateHz,
    pub tempo: TempoSpec,
    pub block_size: u32,
    pub channel_count: u16,
    pub bit_depth: u16,
    pub punch_mode: PunchMode,
    pub pre_roll: PreRollConfig,
    pub post_roll: PostRollConfig,
    pub punch_range: Option<PunchRangeSpec>,
    pub loop_cycle: Option<LoopCycleSpec>,
    pub latency: LatencyCompensationSpec,
    pub monitoring: MonitoringSpec,
    pub max_undo_snapshots: usize,
}

impl SessionConfig {
    pub fn new(sample_rate: SampleRateHz, tempo: TempoSpec) -> SpecResult<Self> {
        let cfg = Self {
            sample_rate,
            tempo,
            block_size: 256,
            channel_count: 2,
            bit_depth: 24,
            punch_mode: PunchMode::AutoRange,
            pre_roll: PreRollConfig::default_spec(),
            post_roll: PostRollConfig::default_spec(),
            punch_range: None,
            loop_cycle: None,
            latency: LatencyCompensationSpec::default_spec(),
            monitoring: MonitoringSpec::default_spec(),
            max_undo_snapshots: 32,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> SpecResult<()> {
        self.sample_rate.validate()?;
        if !(16..=8_192).contains(&self.block_size) || !self.block_size.is_power_of_two() {
            return Err(SpecError::InvalidBlockSize {
                block_size: self.block_size,
            });
        }
        if !(1..=64).contains(&self.channel_count) {
            return Err(SpecError::InvalidChannelCount {
                channels: self.channel_count,
            });
        }
        if !matches!(self.bit_depth, 16 | 24 | 32) {
            return Err(SpecError::InvalidBitDepth {
                bit_depth: self.bit_depth,
            });
        }
        self.pre_roll.validate()?;
        self.monitoring.validate()?;
        if let Some(pr) = &self.punch_range {
            pr.validate()?;
        }
        if let Some(lc) = &self.loop_cycle {
            lc.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AudioClipRegion {
    pub id: RegionId,
    pub track_id: TrackId,
    pub take_id: Option<TakeId>,
    pub timeline_range: SampleRange,
    pub source_offset: u64,
    pub gain_db: f64,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub fade_curve: CrossfadeCurve,
    pub muted: bool,
    pub locked: bool,
    pub pass_index: u32,
    pub is_destructive_slice: bool,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TakeRecord {
    pub id: TakeId,
    pub track_id: TrackId,
    pub pass_index: u32,
    pub captured_range: SampleRange,
    pub preroll_backfill_samples: u64,
    pub postroll_tail_samples: u64,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub zero_cross_adjusted_in: bool,
    pub zero_cross_adjusted_out: bool,
    pub committed: bool,
    pub discarded: bool,
    pub created_seq: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DestructiveSnapshot {
    pub snapshot_id: SnapshotId,
    pub track_id: TrackId,
    pub pass_index: u32,
    pub overwritten_range: SampleRange,
    pub backed_up_regions: Vec<AudioClipRegion>,
    pub created_seq: u64,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompSelection {
    pub take_id: TakeId,
    pub range: SampleRange,
    pub crossfade_samples: u64,
    pub curve: CrossfadeCurve,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CrossfadePlan {
    pub in_start: SampleFrame,
    pub in_end: SampleFrame,
    pub out_start: SampleFrame,
    pub out_end: SampleFrame,
    pub curve: CrossfadeCurve,
    pub zero_crossing_adjusted: bool,
}

impl CrossfadePlan {
    pub fn in_len(&self) -> u64 {
        self.in_end.0.saturating_sub(self.in_start.0)
    }

    pub fn out_len(&self) -> u64 {
        self.out_end.0.saturating_sub(self.out_start.0)
    }

    pub fn preview_in_weights(&self, steps: usize) -> Vec<(f64, f64)> {
        if steps == 0 {
            return Vec::new();
        }
        let denom = if steps == 1 { 1.0 } else { (steps - 1) as f64 };
        let mut out = Vec::with_capacity(steps);
        for idx in 0..steps {
            let t = (idx as f64) / denom;
            out.push(self.curve.evaluate_pair(t));
        }
        out
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PunchEvent {
    pub sequence: u64,
    pub sample_position: SampleFrame,
    pub pass_index: u32,
    pub from_phase: PunchTransitionPhase,
    pub to_phase: PunchTransitionPhase,
    pub kind: PunchEventKind,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreRollRingBuffer {
    capacity: usize,
    storage: Vec<f32>,
    write_cursor: usize,
    total_written: u64,
    overflow_count: u64,
    dropped_samples: u64,
}

impl PreRollRingBuffer {
    pub fn new(capacity: usize) -> SpecResult<Self> {
        if capacity == 0 {
            return Err(SpecError::InvalidBufferCapacity { capacity });
        }
        Ok(Self {
            capacity,
            storage: vec![0.0; capacity],
            write_cursor: 0,
            total_written: 0,
            overflow_count: 0,
            dropped_samples: 0,
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        (self.total_written as usize).min(self.capacity)
    }

    pub fn is_empty(&self) -> bool {
        self.total_written == 0
    }

    pub fn overflow_count(&self) -> u64 {
        self.overflow_count
    }

    pub fn dropped_samples(&self) -> u64 {
        self.dropped_samples
    }

    pub fn total_written(&self) -> u64 {
        self.total_written
    }

    pub fn utilization_ratio(&self) -> f64 {
        (self.len() as f64) / (self.capacity as f64)
    }

    pub fn push_samples(
        &mut self,
        samples: &[f32],
        policy: BufferOverflowPolicy,
        track_id: TrackId,
    ) -> SpecResult<usize> {
        if samples.is_empty() {
            return Ok(0);
        }
        let available_before_wrap = self.capacity.saturating_sub(self.len());
        let overflows = samples.len() > available_before_wrap;
        if overflows {
            let excess = samples.len().saturating_sub(available_before_wrap);
            self.overflow_count = self.overflow_count.saturating_add(1);
            match policy {
                BufferOverflowPolicy::DropOldest => {
                    self.dropped_samples = self.dropped_samples.saturating_add(excess as u64);
                }
                BufferOverflowPolicy::HoldAndWarn => {
                    self.dropped_samples = self.dropped_samples.saturating_add(excess as u64);
                }
                BufferOverflowPolicy::AbortCapture => {
                    self.dropped_samples = self.dropped_samples.saturating_add(excess as u64);
                    return Err(SpecError::BufferOverflowAbort {
                        track_id: track_id.0,
                        dropped: excess,
                    });
                }
                BufferOverflowPolicy::ExpandEmergency => {
                    let existing = self.read_recent(self.len());
                    let new_cap = self
                        .capacity
                        .saturating_add(excess)
                        .max(self.capacity.saturating_mul(2));
                    let mut next = vec![0.0; new_cap];
                    for (idx, val) in existing.iter().enumerate() {
                        next[idx] = *val;
                    }
                    self.storage = next;
                    self.capacity = new_cap;
                    self.write_cursor = existing.len() % self.capacity;
                }
            }
        }
        for sample in samples {
            self.storage[self.write_cursor] = *sample;
            self.write_cursor = (self.write_cursor + 1) % self.capacity;
            self.total_written = self.total_written.saturating_add(1);
        }
        Ok(samples.len())
    }

    pub fn read_recent(&self, requested: usize) -> Vec<f32> {
        let count = requested.min(self.len());
        let mut out = Vec::with_capacity(count);
        let start = (self.write_cursor + self.capacity - count) % self.capacity;
        for idx in 0..count {
            let pos = (start + idx) % self.capacity;
            out.push(self.storage[pos]);
        }
        out
    }

    pub fn clear(&mut self) {
        for item in &mut self.storage {
            *item = 0.0;
        }
        self.write_cursor = 0;
        self.total_written = 0;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrackArmState {
    pub track_id: TrackId,
    pub name: String,
    pub armed: bool,
    pub input_bus: String,
    pub monitor_mode: InputMonitorMode,
    pub active_regions: Vec<AudioClipRegion>,
    pub active_takes: Vec<TakeId>,
    pub total_recorded_samples: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveCaptureState {
    pub track_id: TrackId,
    pub take_id: TakeId,
    pub start_sample: SampleFrame,
    pub last_sample: SampleFrame,
    pub pass_index: u32,
    pub preroll_backfill_samples: u64,
    pub postroll_tail_samples: u64,
    pub peak_dbfs: f64,
    pub rms_dbfs: f64,
    pub rms_samples: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BlockAdvanceOutcome {
    pub start_playhead: SampleFrame,
    pub end_playhead: SampleFrame,
    pub transport_state: TransportState,
    pub phase: PunchTransitionPhase,
    pub loop_pass: u32,
    pub punched_in: bool,
    pub punched_out: bool,
    pub wrapped_loop: bool,
    pub committed_takes: Vec<TakeId>,
    pub created_snapshots: Vec<SnapshotId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PunchAuditReport {
    pub session_id: SessionId,
    pub valid: bool,
    pub issues: Vec<String>,
    pub warnings: Vec<String>,
    pub total_events: usize,
    pub total_takes: usize,
    pub total_snapshots: usize,
    pub total_overwritten_samples: u64,
    pub effective_preroll_samples: u64,
    pub effective_postroll_samples: u64,
    pub compensated_punch_range: Option<SampleRange>,
    pub loop_pass_count: u32,
    pub armed_track_count: usize,
}

pub fn find_nearest_zero_crossing(
    samples: &[f32],
    target_idx: usize,
    max_window: usize,
) -> Option<usize> {
    if samples.len() < 2 || target_idx >= samples.len() {
        return None;
    }
    let start = target_idx.saturating_sub(max_window);
    let end = target_idx
        .saturating_add(max_window)
        .min(samples.len().saturating_sub(1));
    let mut best: Option<(usize, usize)> = None;
    for idx in start..end {
        let a = samples[idx];
        let b = samples[idx + 1];
        if (a <= 0.0 && b >= 0.0) || (a >= 0.0 && b <= 0.0) {
            let candidate = if a.abs() <= b.abs() { idx } else { idx + 1 };
            let dist = candidate.abs_diff(target_idx);
            match best {
                None => best = Some((dist, candidate)),
                Some((best_dist, _)) if dist < best_dist => best = Some((dist, candidate)),
                _ => {}
            }
        }
    }
    best.map(|(_, pos)| pos)
}

pub fn split_region_around_range(
    region: &AudioClipRegion,
    cut: SampleRange,
    next_id_fn: &mut impl FnMut() -> RegionId,
) -> Vec<AudioClipRegion> {
    let Some(overlap) = region.timeline_range.intersection(cut) else {
        return vec![region.clone()];
    };
    let mut out = Vec::new();
    if overlap.start.0 > region.timeline_range.start.0 {
        let mut left = region.clone();
        left.timeline_range = SampleRange {
            start: region.timeline_range.start,
            end: overlap.start,
        };
        left.fade_out_samples = left.fade_out_samples.min(left.timeline_range.len() / 2);
        out.push(left);
    }
    if overlap.end.0 < region.timeline_range.end.0 {
        let consumed = overlap.end.0.saturating_sub(region.timeline_range.start.0);
        let mut right = region.clone();
        right.id = next_id_fn();
        right.timeline_range = SampleRange {
            start: overlap.end,
            end: region.timeline_range.end,
        };
        right.source_offset = region.source_offset.saturating_add(consumed);
        right.fade_in_samples = right.fade_in_samples.min(right.timeline_range.len() / 2);
        out.push(right);
    }
    out
}

pub fn samples_to_seconds(samples: u64, sample_rate: SampleRateHz) -> SpecResult<f64> {
    let sr = sample_rate.validate()?;
    Ok((samples as f64) / (sr as f64))
}

pub fn bars_to_samples(bars: u32, tempo: TempoSpec, sample_rate: SampleRateHz) -> SpecResult<u64> {
    let spb = tempo.samples_per_bar(sample_rate)?;
    Ok((bars as u64).saturating_mul(spb))
}

pub struct PunchSessionEngine {
    session_id: SessionId,
    config: SessionConfig,
    transport_state: TransportState,
    phase: PunchTransitionPhase,
    playhead: SampleFrame,
    count_in_remaining: u64,
    pre_roll_target: Option<SampleFrame>,
    post_roll_end: Option<SampleFrame>,
    current_pass: u32,
    manual_punch_active: bool,
    next_seq: u64,
    next_take_id: u64,
    next_region_id: u64,
    next_snapshot_id: u64,
    total_overwritten_samples: u64,
    tracks: BTreeMap<TrackId, TrackArmState>,
    ring_buffers: BTreeMap<TrackId, PreRollRingBuffer>,
    takes: BTreeMap<TakeId, TakeRecord>,
    active_captures: BTreeMap<TrackId, ActiveCaptureState>,
    snapshots: BTreeMap<SnapshotId, DestructiveSnapshot>,
    snapshot_order: Vec<SnapshotId>,
    events: Vec<PunchEvent>,
}

impl PunchSessionEngine {
    pub fn new(session_id: SessionId, config: SessionConfig) -> SpecResult<Self> {
        config.validate()?;
        Ok(Self {
            session_id,
            config,
            transport_state: TransportState::Stopped,
            phase: PunchTransitionPhase::Idle,
            playhead: SampleFrame(0),
            count_in_remaining: 0,
            pre_roll_target: None,
            post_roll_end: None,
            current_pass: 0,
            manual_punch_active: false,
            next_seq: 1,
            next_take_id: 1,
            next_region_id: 1,
            next_snapshot_id: 1,
            total_overwritten_samples: 0,
            tracks: BTreeMap::new(),
            ring_buffers: BTreeMap::new(),
            takes: BTreeMap::new(),
            active_captures: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            snapshot_order: Vec::new(),
            events: Vec::new(),
        })
    }

    pub fn session_id(&self) -> SessionId {
        self.session_id
    }

    pub fn config(&self) -> &SessionConfig {
        &self.config
    }

    pub fn transport_state(&self) -> TransportState {
        self.transport_state
    }

    pub fn phase(&self) -> PunchTransitionPhase {
        self.phase
    }

    pub fn playhead(&self) -> SampleFrame {
        self.playhead
    }

    pub fn current_pass(&self) -> u32 {
        self.current_pass
    }

    pub fn events(&self) -> &[PunchEvent] {
        &self.events
    }

    pub fn total_overwritten_samples(&self) -> u64 {
        self.total_overwritten_samples
    }

    pub fn register_track(
        &mut self,
        track_id: TrackId,
        name: &str,
        input_bus: &str,
    ) -> SpecResult<()> {
        if self.tracks.contains_key(&track_id) {
            return Err(SpecError::TrackAlreadyExists {
                track_id: track_id.0,
            });
        }
        let ring_cap = self.config.pre_roll.ring_buffer_samples.max(1);
        let ring = PreRollRingBuffer::new(ring_cap)?;
        self.tracks.insert(
            track_id,
            TrackArmState {
                track_id,
                name: String::from(name),
                armed: false,
                input_bus: String::from(input_bus),
                monitor_mode: self.config.monitoring.mode,
                active_regions: Vec::new(),
                active_takes: Vec::new(),
                total_recorded_samples: 0,
            },
        );
        self.ring_buffers.insert(track_id, ring);
        Ok(())
    }

    pub fn arm_track(&mut self, track_id: TrackId, armed: bool) -> SpecResult<()> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SpecError::TrackNotFound {
                track_id: track_id.0,
            })?;
        track.armed = armed;
        Ok(())
    }

    pub fn set_track_monitor_mode(
        &mut self,
        track_id: TrackId,
        mode: InputMonitorMode,
    ) -> SpecResult<()> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(SpecError::TrackNotFound {
                track_id: track_id.0,
            })?;
        track.monitor_mode = mode;
        Ok(())
    }

    pub fn insert_existing_region(&mut self, region: AudioClipRegion) -> SpecResult<()> {
        let track = self
            .tracks
            .get_mut(&region.track_id)
            .ok_or(SpecError::TrackNotFound {
                track_id: region.track_id.0,
            })?;
        track.active_regions.push(region);
        track
            .active_regions
            .sort_by_key(|r| (r.timeline_range.start.0, r.id.0));
        Ok(())
    }

    pub fn set_punch_range(&mut self, range_spec: Option<PunchRangeSpec>) -> SpecResult<()> {
        if let Some(ref pr) = range_spec {
            pr.validate()?;
        }
        self.config.punch_range = range_spec;
        Ok(())
    }

    pub fn set_loop_cycle(&mut self, loop_spec: Option<LoopCycleSpec>) -> SpecResult<()> {
        if let Some(ref lc) = loop_spec {
            lc.validate()?;
        }
        self.config.loop_cycle = loop_spec;
        Ok(())
    }

    pub fn set_punch_mode(&mut self, mode: PunchMode) {
        self.config.punch_mode = mode;
    }

    pub fn set_pre_roll(&mut self, pre_roll: PreRollConfig) -> SpecResult<()> {
        pre_roll.validate()?;
        self.config.pre_roll = pre_roll;
        Ok(())
    }

    pub fn set_post_roll(&mut self, post_roll: PostRollConfig) {
        self.config.post_roll = post_roll;
    }

    pub fn set_latency_compensation(&mut self, latency: LatencyCompensationSpec) {
        self.config.latency = latency;
    }

    pub fn effective_preroll_samples(&self) -> SpecResult<u64> {
        self.config
            .pre_roll
            .effective_samples(self.config.tempo, self.config.sample_rate)
    }

    pub fn effective_postroll_samples(&self) -> SpecResult<u64> {
        self.config
            .post_roll
            .effective_samples(self.config.tempo, self.config.sample_rate)
    }

    pub fn compensated_punch_range(&self) -> SpecResult<SampleRange> {
        let Some(ref pr) = self.config.punch_range else {
            return Err(SpecError::PunchRangeDisabled);
        };
        if !pr.enabled {
            return Err(SpecError::PunchRangeDisabled);
        }
        let comp = self.config.latency.total_compensation_samples();
        Ok(pr.range.shift_left(comp))
    }

    pub fn compute_transport_start(&self, target_start: SampleFrame) -> SpecResult<SampleFrame> {
        let preroll = self.effective_preroll_samples()?;
        Ok(target_start.saturating_sub(preroll))
    }

    pub fn compute_crossfade_plan(&self) -> SpecResult<CrossfadePlan> {
        let Some(ref pr) = self.config.punch_range else {
            return Err(SpecError::PunchRangeDisabled);
        };
        if !pr.enabled {
            return Err(SpecError::PunchRangeDisabled);
        }
        let range = self.compensated_punch_range()?;
        Ok(CrossfadePlan {
            in_start: range.start,
            in_end: range.start.saturating_add(pr.crossfade_in_samples),
            out_start: range.end.saturating_sub(pr.crossfade_out_samples),
            out_end: range.end,
            curve: pr.crossfade_curve,
            zero_crossing_adjusted: pr.snap_to_zero_crossing,
        })
    }

    pub fn armed_tracks(&self) -> Vec<TrackId> {
        self.tracks
            .values()
            .filter(|t| t.armed)
            .map(|t| t.track_id)
            .collect()
    }

    pub fn evaluate_monitor_source(
        &self,
        track_id: TrackId,
        playhead: SampleFrame,
    ) -> SpecResult<MonitorSignalSource> {
        let track = self.tracks.get(&track_id).ok_or(SpecError::TrackNotFound {
            track_id: track_id.0,
        })?;
        if !track.armed {
            return Ok(MonitorSignalSource::TimelinePlayback);
        }
        let in_capture = self.active_captures.contains_key(&track_id)
            || self
                .config
                .punch_range
                .as_ref()
                .is_some_and(|pr| pr.enabled && pr.range.contains(playhead));
        match track.monitor_mode {
            InputMonitorMode::Off => Ok(MonitorSignalSource::Muted),
            InputMonitorMode::AlwaysOn => Ok(MonitorSignalSource::LiveInput),
            InputMonitorMode::AutoInput => {
                if in_capture || !self.transport_state.is_rolling() {
                    Ok(MonitorSignalSource::LiveInput)
                } else {
                    Ok(MonitorSignalSource::TimelinePlayback)
                }
            }
            InputMonitorMode::TapeMachineStyle => {
                if self.transport_state == TransportState::Recording || in_capture {
                    Ok(MonitorSignalSource::LiveInput)
                } else if self.transport_state == TransportState::PreRoll
                    || self.transport_state == TransportState::PostRoll
                {
                    Ok(MonitorSignalSource::BlendedCue)
                } else {
                    Ok(MonitorSignalSource::TimelinePlayback)
                }
            }
        }
    }

    pub fn push_preroll_audio(&mut self, track_id: TrackId, samples: &[f32]) -> SpecResult<usize> {
        if !self.tracks.contains_key(&track_id) {
            return Err(SpecError::TrackNotFound {
                track_id: track_id.0,
            });
        }
        let policy = self.config.pre_roll.overflow_policy;
        let ring = self
            .ring_buffers
            .get_mut(&track_id)
            .ok_or(SpecError::TrackNotFound {
                track_id: track_id.0,
            })?;
        let before_overflow = ring.overflow_count();
        let written = ring.push_samples(samples, policy, track_id)?;
        if ring.overflow_count() > before_overflow {
            self.record_event(
                self.playhead,
                self.phase,
                self.phase,
                PunchEventKind::BufferOverflowDetected,
                format!("轨道 {} 预卷缓冲溢出", track_id.0),
            );
        }
        Ok(written)
    }

    pub fn begin_transport(&mut self, start_pos: SampleFrame) -> SpecResult<()> {
        if self.transport_state.is_rolling() {
            return Err(SpecError::InvalidStateTransition {
                from: String::from(self.transport_state.label_zh()),
                action: String::from("启动走带"),
            });
        }
        let armed = self.armed_tracks();
        if armed.is_empty() {
            return Err(SpecError::NoArmedTracks);
        }
        if self.config.punch_mode.requires_range()
            && !self
                .config
                .punch_range
                .as_ref()
                .is_some_and(|pr| pr.enabled)
        {
            return Err(SpecError::PunchRangeDisabled);
        }

        let target = if let Some(ref pr) = self.config.punch_range {
            if pr.enabled && self.config.punch_mode == PunchMode::AutoRange {
                pr.range.start
            } else {
                start_pos
            }
        } else {
            start_pos
        };
        let roll_start = self.compute_transport_start(target)?;
        self.playhead = roll_start;
        self.pre_roll_target = if self.config.pre_roll.enabled && target.0 > roll_start.0 {
            Some(target)
        } else {
            None
        };
        self.post_roll_end = None;
        self.current_pass = 1;
        self.manual_punch_active = false;
        self.count_in_remaining = self
            .config
            .pre_roll
            .count_in_samples(self.config.tempo, self.config.sample_rate)?;

        if self.count_in_remaining > 0 {
            self.transport_state = TransportState::CountIn;
            self.phase = PunchTransitionPhase::ApproachingPreRoll;
            self.record_event(
                self.playhead,
                PunchTransitionPhase::Idle,
                self.phase,
                PunchEventKind::CountInStarted,
                format!("预备拍 {} 采样", self.count_in_remaining),
            );
        } else if self.pre_roll_target.is_some() {
            self.transport_state = TransportState::PreRoll;
            self.phase = PunchTransitionPhase::InPreRoll;
            self.record_event(
                self.playhead,
                PunchTransitionPhase::Idle,
                self.phase,
                PunchEventKind::PreRollEntered,
                format!("预卷起点 {} 目标 {}", roll_start.0, target.0),
            );
        } else {
            self.transport_state = TransportState::PunchArmed;
            self.phase = PunchTransitionPhase::ApproachingPreRoll;
        }
        Ok(())
    }

    pub fn manual_punch_in(&mut self) -> SpecResult<()> {
        if !self.transport_state.is_rolling() {
            return Err(SpecError::InvalidStateTransition {
                from: String::from(self.transport_state.label_zh()),
                action: String::from("手动穿插切入"),
            });
        }
        if self.manual_punch_active {
            return Err(SpecError::InvalidStateTransition {
                from: String::from(self.transport_state.label_zh()),
                action: String::from("重复切入"),
            });
        }
        self.manual_punch_active = true;
        self.start_capture_for_armed(self.playhead)?;
        Ok(())
    }

    pub fn manual_punch_out(&mut self) -> SpecResult<Vec<TakeId>> {
        if !self.active_captures_present() {
            return Err(SpecError::InvalidStateTransition {
                from: String::from(self.transport_state.label_zh()),
                action: String::from("手动穿插切出"),
            });
        }
        self.manual_punch_active = false;
        let committed = self.finish_capture_for_armed(self.playhead, false)?;
        let postroll = self.effective_postroll_samples()?;
        if postroll > 0 {
            self.post_roll_end = Some(self.playhead.saturating_add(postroll));
            self.transport_state = TransportState::PostRoll;
            let from = self.phase;
            self.phase = PunchTransitionPhase::InPostRoll;
            self.record_event(
                self.playhead,
                from,
                self.phase,
                PunchEventKind::PostRollEntered,
                format!("后卷长度 {} 采样", postroll),
            );
        } else {
            self.transport_state = TransportState::Playing;
            self.phase = PunchTransitionPhase::Finalized;
        }
        Ok(committed)
    }

    pub fn advance_block(
        &mut self,
        frames: u64,
        peak_dbfs: f64,
        rms_dbfs: f64,
    ) -> SpecResult<BlockAdvanceOutcome> {
        if !self.transport_state.is_rolling() {
            return Err(SpecError::InvalidStateTransition {
                from: String::from(self.transport_state.label_zh()),
                action: String::from("推进音频块"),
            });
        }
        let start_playhead = self.playhead;
        let mut punched_in = false;
        let mut punched_out = false;
        let mut wrapped_loop = false;
        let mut committed_takes = Vec::new();
        let mut created_snapshots = Vec::new();

        if self.transport_state == TransportState::CountIn {
            if frames < self.count_in_remaining {
                self.count_in_remaining = self.count_in_remaining.saturating_sub(frames);
                return Ok(BlockAdvanceOutcome {
                    start_playhead,
                    end_playhead: self.playhead,
                    transport_state: self.transport_state,
                    phase: self.phase,
                    loop_pass: self.current_pass,
                    punched_in,
                    punched_out,
                    wrapped_loop,
                    committed_takes,
                    created_snapshots,
                });
            }
            let overflow_frames = frames.saturating_sub(self.count_in_remaining);
            self.count_in_remaining = 0;
            if self.pre_roll_target.is_some() {
                self.transport_state = TransportState::PreRoll;
                let from = self.phase;
                self.phase = PunchTransitionPhase::InPreRoll;
                self.record_event(
                    self.playhead,
                    from,
                    self.phase,
                    PunchEventKind::PreRollEntered,
                    String::from("预备拍结束，进入预卷"),
                );
            } else {
                self.transport_state = TransportState::PunchArmed;
                self.phase = PunchTransitionPhase::ApproachingPreRoll;
            }
            if overflow_frames > 0 {
                return self.advance_block(overflow_frames, peak_dbfs, rms_dbfs);
            }
            return Ok(BlockAdvanceOutcome {
                start_playhead,
                end_playhead: self.playhead,
                transport_state: self.transport_state,
                phase: self.phase,
                loop_pass: self.current_pass,
                punched_in,
                punched_out,
                wrapped_loop,
                committed_takes,
                created_snapshots,
            });
        }

        let next_pos = self.playhead.saturating_add(frames);

        if self.transport_state == TransportState::PreRoll {
            if let Some(target) = self.pre_roll_target {
                if next_pos.0 >= target.0 {
                    self.pre_roll_target = None;
                    if self.config.punch_mode == PunchMode::AutoRange {
                        self.playhead = target;
                        let snaps = self.start_capture_for_armed(target)?;
                        created_snapshots.extend(snaps);
                        punched_in = true;
                    } else {
                        self.transport_state = TransportState::PunchArmed;
                        self.phase = PunchTransitionPhase::ApproachingPreRoll;
                    }
                }
            }
        }

        if let Some(ref pr) = self.config.punch_range.clone() {
            if pr.enabled && self.config.punch_mode == PunchMode::AutoRange {
                let comp_range = self.compensated_punch_range()?;
                if !self.active_captures_present()
                    && self.transport_state != TransportState::PostRoll
                    && next_pos.0 >= comp_range.start.0
                    && start_playhead.0 < comp_range.end.0
                {
                    let snaps = self.start_capture_for_armed(comp_range.start)?;
                    created_snapshots.extend(snaps);
                    punched_in = true;
                }
            }
        }

        if self.active_captures_present() {
            for cap in self.active_captures.values_mut() {
                cap.last_sample = next_pos;
                if peak_dbfs > cap.peak_dbfs {
                    cap.peak_dbfs = peak_dbfs;
                }
                cap.rms_dbfs = ((cap.rms_dbfs * (cap.rms_samples as f64)) + rms_dbfs)
                    / ((cap.rms_samples + 1) as f64);
                cap.rms_samples = cap.rms_samples.saturating_add(1);
            }
        }

        self.playhead = next_pos;

        if let Some(ref lc) = self.config.loop_cycle.clone() {
            if lc.enabled && self.playhead.0 >= lc.range.end.0 {
                if self.active_captures_present() {
                    let take_ids = self.finish_capture_for_armed(lc.range.end, false)?;
                    committed_takes.extend(take_ids);
                    punched_out = true;
                }
                wrapped_loop = true;
                if lc.max_passes > 0 && self.current_pass >= lc.max_passes {
                    self.transport_state = TransportState::Stopped;
                    let from = self.phase;
                    self.phase = PunchTransitionPhase::Finalized;
                    self.record_event(
                        self.playhead,
                        from,
                        self.phase,
                        PunchEventKind::CaptureFinalized,
                        format!("达到最大循环轮次 {}", lc.max_passes),
                    );
                } else {
                    self.current_pass = self.current_pass.saturating_add(1);
                    let wrap_pos = if lc.preserve_preroll_on_wrap {
                        self.compute_transport_start(lc.range.start)?
                    } else {
                        lc.range.start
                    };
                    self.playhead = wrap_pos;
                    let from = self.phase;
                    self.phase = PunchTransitionPhase::ActiveCapture;
                    self.record_event(
                        self.playhead,
                        from,
                        self.phase,
                        PunchEventKind::LoopWrapped,
                        format!("循环进入第 {} 轮", self.current_pass),
                    );
                    if !lc.preserve_preroll_on_wrap {
                        let snaps = self.start_capture_for_armed(lc.range.start)?;
                        created_snapshots.extend(snaps);
                        punched_in = true;
                    } else {
                        self.pre_roll_target = Some(lc.range.start);
                        self.transport_state = TransportState::PreRoll;
                        self.phase = PunchTransitionPhase::InPreRoll;
                    }
                }
                return Ok(BlockAdvanceOutcome {
                    start_playhead,
                    end_playhead: self.playhead,
                    transport_state: self.transport_state,
                    phase: self.phase,
                    loop_pass: self.current_pass,
                    punched_in,
                    punched_out,
                    wrapped_loop,
                    committed_takes,
                    created_snapshots,
                });
            }
        }

        if let Some(ref pr) = self.config.punch_range.clone() {
            if pr.enabled
                && self.config.punch_mode == PunchMode::AutoRange
                && self.active_captures_present()
            {
                let comp_range = self.compensated_punch_range()?;
                if self.playhead.0 >= comp_range.end.0 {
                    let take_ids = self.finish_capture_for_armed(comp_range.end, false)?;
                    committed_takes.extend(take_ids);
                    punched_out = true;
                    let postroll = self.effective_postroll_samples()?;
                    if postroll > 0 {
                        self.post_roll_end = Some(comp_range.end.saturating_add(postroll));
                        self.transport_state = TransportState::PostRoll;
                        let from = self.phase;
                        self.phase = PunchTransitionPhase::InPostRoll;
                        self.record_event(
                            self.playhead,
                            from,
                            self.phase,
                            PunchEventKind::PostRollEntered,
                            format!("自动切出后进入后卷 {} 采样", postroll),
                        );
                    } else {
                        self.transport_state = TransportState::Stopped;
                        let from = self.phase;
                        self.phase = PunchTransitionPhase::Finalized;
                        self.record_event(
                            self.playhead,
                            from,
                            self.phase,
                            PunchEventKind::CaptureFinalized,
                            String::from("自动穿插区间录制完成"),
                        );
                    }
                }
            }
        }

        if self.transport_state == TransportState::PostRoll {
            if let Some(end) = self.post_roll_end {
                if self.playhead.0 >= end.0 {
                    self.post_roll_end = None;
                    let from = self.phase;
                    if self.config.post_roll.auto_stop_after_post_roll {
                        self.transport_state = TransportState::Stopped;
                        self.phase = PunchTransitionPhase::Finalized;
                        self.record_event(
                            self.playhead,
                            from,
                            self.phase,
                            PunchEventKind::CaptureFinalized,
                            String::from("后卷结束，自动停止走带"),
                        );
                    } else {
                        self.transport_state = TransportState::Playing;
                        self.phase = PunchTransitionPhase::Finalized;
                    }
                    self.record_event(
                        self.playhead,
                        self.phase,
                        self.phase,
                        PunchEventKind::AutoInputSwitchedToPlayback,
                        String::from("已切换回时间线回放监听"),
                    );
                }
            }
        }

        Ok(BlockAdvanceOutcome {
            start_playhead,
            end_playhead: self.playhead,
            transport_state: self.transport_state,
            phase: self.phase,
            loop_pass: self.current_pass,
            punched_in,
            punched_out,
            wrapped_loop,
            committed_takes,
            created_snapshots,
        })
    }

    pub fn abort_capture(&mut self, reason: CaptureFailureReason) -> SpecResult<()> {
        let from = self.phase;
        self.active_captures.clear();
        self.manual_punch_active = false;
        self.pre_roll_target = None;
        self.post_roll_end = None;
        self.transport_state = TransportState::Stopped;
        self.phase = PunchTransitionPhase::Idle;
        self.record_event(
            self.playhead,
            from,
            self.phase,
            PunchEventKind::CaptureAborted,
            format!("中止原因：{}", reason.label_zh()),
        );
        Ok(())
    }

    pub fn stop_transport(&mut self) -> SpecResult<Vec<TakeId>> {
        let mut committed = Vec::new();
        if self.active_captures_present() {
            let short_discard = self.should_discard_short_tail(self.playhead);
            committed = self.finish_capture_for_armed(self.playhead, short_discard)?;
        }
        let from = self.phase;
        self.manual_punch_active = false;
        self.pre_roll_target = None;
        self.post_roll_end = None;
        self.transport_state = TransportState::Stopped;
        self.phase = PunchTransitionPhase::Finalized;
        self.record_event(
            self.playhead,
            from,
            self.phase,
            PunchEventKind::CaptureFinalized,
            String::from("用户停止走带"),
        );
        Ok(committed)
    }

    pub fn undo_last_destructive_snapshot(&mut self) -> SpecResult<SnapshotId> {
        let snap_id = self
            .snapshot_order
            .pop()
            .ok_or(SpecError::EmptySnapshotStack)?;
        let snapshot = self
            .snapshots
            .remove(&snap_id)
            .ok_or(SpecError::SnapshotNotFound {
                snapshot_id: snap_id.0,
            })?;
        let track = self
            .tracks
            .get_mut(&snapshot.track_id)
            .ok_or(SpecError::TrackNotFound {
                track_id: snapshot.track_id.0,
            })?;
        track.active_regions = snapshot.backed_up_regions;
        track
            .active_regions
            .sort_by_key(|r| (r.timeline_range.start.0, r.id.0));
        self.record_event(
            snapshot.overwritten_range.start,
            self.phase,
            self.phase,
            PunchEventKind::ManualUndoRestored,
            format!(
                "已从快照 {} 恢复轨道 {}",
                snapshot.snapshot_id.0, snapshot.track_id.0
            ),
        );
        Ok(snap_id)
    }

    pub fn apply_comp_selection(
        &mut self,
        track_id: TrackId,
        mut selections: Vec<CompSelection>,
    ) -> SpecResult<Vec<AudioClipRegion>> {
        if !self.tracks.contains_key(&track_id) {
            return Err(SpecError::TrackNotFound {
                track_id: track_id.0,
            });
        }
        selections.sort_by_key(|s| (s.range.start.0, s.range.end.0));
        for pair in selections.windows(2) {
            if pair[0].range.overlaps(pair[1].range) {
                return Err(SpecError::CompSelectionOverlap {
                    track_id: track_id.0,
                });
            }
        }
        let mut built = Vec::with_capacity(selections.len());
        for sel in selections {
            let (take_id, take_start, take_pass) = {
                let take = self
                    .takes
                    .get(&sel.take_id)
                    .ok_or(SpecError::CompTakeNotFound {
                        take_id: sel.take_id.0,
                    })?;
                (take.id, take.captured_range.start.0, take.pass_index)
            };
            let id = self.alloc_region_id();
            let fade = sel.crossfade_samples.min(sel.range.len() / 2);
            built.push(AudioClipRegion {
                id,
                track_id,
                take_id: Some(take_id),
                timeline_range: sel.range,
                source_offset: sel.range.start.0.saturating_sub(take_start),
                gain_db: 0.0,
                fade_in_samples: fade,
                fade_out_samples: fade,
                fade_curve: sel.curve,
                muted: false,
                locked: false,
                pass_index: take_pass,
                is_destructive_slice: false,
                label: format!("Comp-T{}", take_id.0),
            });
        }
        Ok(built)
    }

    pub fn timeline_regions_for_track(
        &self,
        track_id: TrackId,
    ) -> SpecResult<Vec<AudioClipRegion>> {
        let track = self.tracks.get(&track_id).ok_or(SpecError::TrackNotFound {
            track_id: track_id.0,
        })?;
        Ok(track.active_regions.clone())
    }

    pub fn active_takes_for_track(&self, track_id: TrackId) -> SpecResult<Vec<TakeRecord>> {
        let track = self.tracks.get(&track_id).ok_or(SpecError::TrackNotFound {
            track_id: track_id.0,
        })?;
        let mut out = Vec::with_capacity(track.active_takes.len());
        for id in &track.active_takes {
            if let Some(rec) = self.takes.get(id) {
                out.push(rec.clone());
            }
        }
        Ok(out)
    }

    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    pub fn build_audit_report(&self) -> PunchAuditReport {
        let mut issues = Vec::new();
        let mut warnings = Vec::new();
        let armed_track_count = self.armed_tracks().len();
        if armed_track_count == 0 {
            warnings.push(String::from("当前没有预备录音轨道"));
        }
        let effective_preroll_samples = self.effective_preroll_samples().unwrap_or(0);
        let effective_postroll_samples = self.effective_postroll_samples().unwrap_or(0);
        let latency_total = self.config.latency.total_compensation_samples();
        if self.config.pre_roll.enabled && latency_total > effective_preroll_samples {
            warnings.push(format!(
                "延迟补偿 {} 采样大于有效预卷 {} 采样",
                latency_total, effective_preroll_samples
            ));
        }
        let compensated_punch_range = self.compensated_punch_range().ok();
        if self.config.punch_mode.requires_range() && compensated_punch_range.is_none() {
            issues.push(String::from("自动区间穿插模式要求启用有效的穿插区间"));
        }
        if let Some(ref lc) = self.config.loop_cycle {
            if lc.enabled
                && lc.record_mode.is_destructive()
                && lc.destructive_policy == DestructivePolicy::Forbid
            {
                issues.push(String::from("破坏性循环模式与禁止策略冲突"));
            }
        }
        let mut unique_tracks = BTreeSet::new();
        for take in self.takes.values() {
            unique_tracks.insert(take.track_id);
        }
        PunchAuditReport {
            session_id: self.session_id,
            valid: issues.is_empty(),
            issues,
            warnings,
            total_events: self.events.len(),
            total_takes: self.takes.len(),
            total_snapshots: self.snapshots.len(),
            total_overwritten_samples: self.total_overwritten_samples,
            effective_preroll_samples,
            effective_postroll_samples,
            compensated_punch_range,
            loop_pass_count: self.current_pass,
            armed_track_count,
        }
    }

    pub fn export_state_summary(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        map.insert(String::from("session_id"), self.session_id.0.to_string());
        map.insert(
            String::from("transport_state"),
            String::from(self.transport_state.label_zh()),
        );
        map.insert(String::from("phase"), String::from(self.phase.label_zh()));
        map.insert(
            String::from("punch_mode"),
            String::from(self.config.punch_mode.label_zh()),
        );
        map.insert(String::from("playhead"), self.playhead.0.to_string());
        map.insert(String::from("current_pass"), self.current_pass.to_string());
        map.insert(String::from("total_takes"), self.takes.len().to_string());
        map.insert(
            String::from("total_snapshots"),
            self.snapshots.len().to_string(),
        );
        map.insert(
            String::from("total_overwritten_samples"),
            self.total_overwritten_samples.to_string(),
        );
        map
    }

    fn active_captures_present(&self) -> bool {
        !self.active_captures.is_empty()
    }

    fn should_discard_short_tail(&self, end_pos: SampleFrame) -> bool {
        let Some(ref lc) = self.config.loop_cycle else {
            return false;
        };
        if !lc.enabled || lc.discard_short_tail_ratio <= 0.0 {
            return false;
        }
        let loop_len = lc.range.len() as f64;
        if loop_len <= 0.0 {
            return false;
        }
        let cap_len = self
            .active_captures
            .values()
            .next()
            .map(|c| end_pos.0.saturating_sub(c.start_sample.0))
            .unwrap_or(0) as f64;
        self.current_pass > 1 && (cap_len / loop_len) < lc.discard_short_tail_ratio
    }

    fn start_capture_for_armed(&mut self, start_pos: SampleFrame) -> SpecResult<Vec<SnapshotId>> {
        let armed = self.armed_tracks();
        if armed.is_empty() {
            return Err(SpecError::NoArmedTracks);
        }
        let mut created_snapshots = Vec::new();
        let is_destructive = self
            .config
            .loop_cycle
            .as_ref()
            .is_some_and(|lc| lc.enabled && lc.record_mode.is_destructive());
        let policy = self
            .config
            .loop_cycle
            .as_ref()
            .map(|lc| lc.destructive_policy)
            .unwrap_or(DestructivePolicy::Forbid);
        let target_range = self
            .config
            .punch_range
            .as_ref()
            .map(|p| p.range)
            .or_else(|| self.config.loop_cycle.as_ref().map(|l| l.range))
            .unwrap_or(SampleRange {
                start: start_pos,
                end: start_pos.saturating_add(1),
            });

        for track_id in armed {
            if is_destructive {
                if policy == DestructivePolicy::Forbid {
                    return Err(SpecError::DestructiveForbidden {
                        mode: String::from("破坏性覆盖"),
                    });
                }
                if policy == DestructivePolicy::AllowWithSnapshot {
                    if let Some(snap_id) =
                        self.create_destructive_snapshot(track_id, target_range, "覆盖前自动快照")?
                    {
                        created_snapshots.push(snap_id);
                    }
                }
            }
            let backfill = if self.config.pre_roll.allow_preroll_backfill {
                self.ring_buffers
                    .get(&track_id)
                    .map(|rb| rb.len() as u64)
                    .unwrap_or(0)
            } else {
                0
            };
            let take_id = self.alloc_take_id();
            self.active_captures.insert(
                track_id,
                ActiveCaptureState {
                    track_id,
                    take_id,
                    start_sample: start_pos,
                    last_sample: start_pos,
                    pass_index: self.current_pass,
                    preroll_backfill_samples: backfill,
                    postroll_tail_samples: 0,
                    peak_dbfs: -120.0,
                    rms_dbfs: -120.0,
                    rms_samples: 0,
                },
            );
        }

        let from = self.phase;
        self.transport_state = TransportState::Recording;
        self.phase = PunchTransitionPhase::ActiveCapture;
        self.record_event(
            start_pos,
            from,
            self.phase,
            PunchEventKind::AutoInputSwitchedToInput,
            String::from("穿插切入，自动切换为实时输入监听"),
        );
        self.record_event(
            start_pos,
            from,
            self.phase,
            PunchEventKind::PunchInTriggered,
            format!("第 {} 轮开始录入", self.current_pass),
        );
        Ok(created_snapshots)
    }

    fn finish_capture_for_armed(
        &mut self,
        end_pos: SampleFrame,
        discard: bool,
    ) -> SpecResult<Vec<TakeId>> {
        let captures: Vec<ActiveCaptureState> = self.active_captures.values().cloned().collect();
        self.active_captures.clear();
        let mut committed_ids = Vec::new();
        let mode = self
            .config
            .loop_cycle
            .as_ref()
            .filter(|lc| lc.enabled)
            .map(|lc| lc.record_mode)
            .unwrap_or(LoopRecordMode::NonDestructiveTakes);
        let auto_mute_prior = self
            .config
            .loop_cycle
            .as_ref()
            .is_some_and(|lc| lc.enabled && lc.auto_mute_prior_takes);
        let (fade_in, fade_out, curve) = self
            .config
            .punch_range
            .as_ref()
            .map(|p| {
                (
                    p.crossfade_in_samples,
                    p.crossfade_out_samples,
                    p.crossfade_curve,
                )
            })
            .unwrap_or((128, 128, CrossfadeCurve::EqualPower));
        let zero_cross = self
            .config
            .punch_range
            .as_ref()
            .is_some_and(|p| p.snap_to_zero_crossing);

        for cap in captures {
            let safe_end = if end_pos.0 > cap.start_sample.0 {
                end_pos
            } else {
                cap.start_sample.saturating_add(1)
            };
            let range = SampleRange {
                start: cap.start_sample,
                end: safe_end,
            };
            let tail_samples = if self.config.post_roll.keep_tail_samples {
                self.effective_postroll_samples().unwrap_or(0)
            } else {
                0
            };
            let seq = self.next_seq;
            let take = TakeRecord {
                id: cap.take_id,
                track_id: cap.track_id,
                pass_index: cap.pass_index,
                captured_range: range,
                preroll_backfill_samples: cap.preroll_backfill_samples,
                postroll_tail_samples: tail_samples,
                peak_dbfs: cap.peak_dbfs,
                rms_dbfs: cap.rms_dbfs,
                zero_cross_adjusted_in: zero_cross,
                zero_cross_adjusted_out: zero_cross,
                committed: !discard,
                discarded: discard,
                created_seq: seq,
            };
            self.takes.insert(take.id, take);

            if !discard {
                let mut next_region_counter = self.next_region_id;
                let mut alloc = || {
                    let id = RegionId(next_region_counter);
                    next_region_counter = next_region_counter.saturating_add(1);
                    id
                };
                let region_id = alloc();
                let mut overwritten_event_len: Option<u64> = None;
                if let Some(track) = self.tracks.get_mut(&cap.track_id) {
                    if mode.is_destructive() {
                        let mut kept = Vec::new();
                        let mut overwritten_len = 0_u64;
                        for existing in &track.active_regions {
                            if existing.locked && existing.timeline_range.overlaps(range) {
                                return Err(SpecError::RegionLocked {
                                    region_id: existing.id.0,
                                });
                            }
                            if let Some(ov) = existing.timeline_range.intersection(range) {
                                overwritten_len = overwritten_len.saturating_add(ov.len());
                            }
                            let pieces = split_region_around_range(existing, range, &mut alloc);
                            kept.extend(pieces);
                        }
                        self.total_overwritten_samples = self
                            .total_overwritten_samples
                            .saturating_add(overwritten_len);
                        track.active_regions = kept;
                        overwritten_event_len = Some(overwritten_len);
                    } else if auto_mute_prior && mode != LoopRecordMode::SoundOnSoundOverdub {
                        for existing in &mut track.active_regions {
                            if existing.timeline_range.overlaps(range) {
                                existing.muted = true;
                            }
                        }
                    }

                    let len_half = range.len() / 2;
                    track.active_regions.push(AudioClipRegion {
                        id: region_id,
                        track_id: cap.track_id,
                        take_id: Some(cap.take_id),
                        timeline_range: range,
                        source_offset: 0,
                        gain_db: 0.0,
                        fade_in_samples: fade_in.min(len_half),
                        fade_out_samples: fade_out.min(len_half),
                        fade_curve: curve,
                        muted: false,
                        locked: false,
                        pass_index: cap.pass_index,
                        is_destructive_slice: mode.is_destructive(),
                        label: format!("Take-P{}-{}", cap.pass_index, cap.take_id.0),
                    });
                    track
                        .active_regions
                        .sort_by_key(|r| (r.timeline_range.start.0, r.id.0));
                    track.active_takes.push(cap.take_id);
                    track.total_recorded_samples =
                        track.total_recorded_samples.saturating_add(range.len());
                }
                self.next_region_id = next_region_counter;
                if let Some(overwritten_len) = overwritten_event_len {
                    self.record_event(
                        range.start,
                        self.phase,
                        self.phase,
                        PunchEventKind::DestructiveRangeOverwritten,
                        format!("轨道 {} 覆盖 {} 采样", cap.track_id.0, overwritten_len),
                    );
                }
                committed_ids.push(cap.take_id);
                self.record_event(
                    end_pos,
                    self.phase,
                    PunchTransitionPhase::CrossfadingOut,
                    PunchEventKind::TakeCommitted,
                    format!("Take {} 已提交至轨道 {}", cap.take_id.0, cap.track_id.0),
                );
            }
        }

        let from = self.phase;
        self.record_event(
            end_pos,
            from,
            PunchTransitionPhase::CrossfadingOut,
            PunchEventKind::PunchOutTriggered,
            format!("第 {} 轮完成切出", self.current_pass),
        );
        Ok(committed_ids)
    }

    fn create_destructive_snapshot(
        &mut self,
        track_id: TrackId,
        range: SampleRange,
        reason: &str,
    ) -> SpecResult<Option<SnapshotId>> {
        let track = self.tracks.get(&track_id).ok_or(SpecError::TrackNotFound {
            track_id: track_id.0,
        })?;
        for existing in &track.active_regions {
            if existing.locked && existing.timeline_range.overlaps(range) {
                return Err(SpecError::RegionLocked {
                    region_id: existing.id.0,
                });
            }
        }
        let snap_id = SnapshotId(self.next_snapshot_id);
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);
        let snap = DestructiveSnapshot {
            snapshot_id: snap_id,
            track_id,
            pass_index: self.current_pass,
            overwritten_range: range,
            backed_up_regions: track.active_regions.clone(),
            created_seq: self.next_seq,
            reason: String::from(reason),
        };
        self.snapshots.insert(snap_id, snap);
        self.snapshot_order.push(snap_id);
        while self.snapshot_order.len() > self.config.max_undo_snapshots.max(1) {
            let oldest = self.snapshot_order.remove(0);
            self.snapshots.remove(&oldest);
        }
        self.record_event(
            range.start,
            self.phase,
            self.phase,
            PunchEventKind::DestructiveSnapshotSaved,
            format!("轨道 {} 保存快照 {}", track_id.0, snap_id.0),
        );
        Ok(Some(snap_id))
    }

    fn alloc_take_id(&mut self) -> TakeId {
        let id = TakeId(self.next_take_id);
        self.next_take_id = self.next_take_id.saturating_add(1);
        id
    }

    fn alloc_region_id(&mut self) -> RegionId {
        let id = RegionId(self.next_region_id);
        self.next_region_id = self.next_region_id.saturating_add(1);
        id
    }

    fn record_event(
        &mut self,
        sample_position: SampleFrame,
        from_phase: PunchTransitionPhase,
        to_phase: PunchTransitionPhase,
        kind: PunchEventKind,
        detail: String,
    ) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.events.push(PunchEvent {
            sequence: seq,
            sample_position,
            pass_index: self.current_pass,
            from_phase,
            to_phase,
            kind,
            detail,
        });
    }
}

#[cfg(test)]
mod tests;
