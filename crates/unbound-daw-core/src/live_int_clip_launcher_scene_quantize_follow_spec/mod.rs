use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_TRACKS: usize = 64;
const MAX_SCENES: usize = 128;
const MAX_HISTORY_EVENTS: usize = 512;
const MAX_PENDING_COMMANDS: usize = 256;
const TICKS_PER_BEAT: u64 = 960;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 999.0;
const MIN_NUMERATOR: u8 = 1;
const MAX_NUMERATOR: u8 = 32;
const MAX_WEIGHT: u32 = 1000;
const MAX_FOLLOW_CHAIN_DEPTH: u16 = 32;
const MAX_NAME_LEN: usize = 64;
const DEFAULT_LOOKAHEAD_TICKS: u64 = 0;
const DEFAULT_EARLY_LATCH_TICKS: u64 = 12;
const MIN_CLIP_LENGTH_TICKS: u64 = 1;
const MAX_CLIP_LENGTH_TICKS: u64 = 61_440_000;
const DEFAULT_RNG_SEED: u64 = 0x5A3C_9E7B_1D4F_2A85;
const SPLITMIX_INCREMENT: u64 = 0x9E37_79B9_7F4A_7C15;
const SPLITMIX_MULT_A: u64 = 0xBF58_476D_1CE4_E5B9;
const SPLITMIX_MULT_B: u64 = 0x94D0_49BB_1331_11EB;
const MAX_VELOCITY: f64 = 1.0;
const MIN_VELOCITY: f64 = 0.0;
const MAX_VOLUME_DB: f64 = 12.0;
const MIN_VOLUME_DB: f64 = -96.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LauncherError {
    TrackLimitExceeded {
        max: usize,
    },
    SceneLimitExceeded {
        max: usize,
    },
    PendingLimitExceeded {
        max: usize,
    },
    TrackNotFound {
        track_id: u32,
    },
    SceneNotFound {
        scene_id: u32,
    },
    ClipNotFound {
        track_id: u32,
        scene_id: u32,
    },
    DuplicateTrack {
        track_id: u32,
    },
    DuplicateScene {
        scene_id: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidTempo {
        bpm: String,
    },
    InvalidLoopRegion {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidClipLength {
        length_ticks: u64,
    },
    InvalidQuantizeTicks {
        ticks: u64,
    },
    InvalidFollowWeight {
        weight: u32,
        max: u32,
    },
    InvalidNameLength {
        len: usize,
        max: usize,
    },
    InvalidVelocity {
        velocity: String,
    },
    InvalidVolumeDb {
        volume_db: String,
    },
    InvalidFollowChainDepth {
        depth: u16,
        max: u16,
    },
    TransportBackward {
        current_tick: u64,
        target_tick: u64,
    },
    StopButtonDisabled {
        track_id: u32,
        scene_id: u32,
    },
    TrackStopDisabled {
        track_id: u32,
    },
    SlotMuted {
        track_id: u32,
        scene_id: u32,
    },
    GateNotSupported {
        track_id: u32,
        scene_id: u32,
    },
    FollowActionLoopGuard {
        track_id: u32,
        scene_id: u32,
        depth: u16,
    },
    EmptyScene {
        scene_id: u32,
    },
    StateInvariantViolation {
        detail: String,
    },
}

impl fmt::Display for LauncherError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TrackLimitExceeded { max } => {
                write!(f, "轨道数量超过上限（最大 {} 条）", max)
            }
            Self::SceneLimitExceeded { max } => {
                write!(f, "场景数量超过上限（最大 {} 个）", max)
            }
            Self::PendingLimitExceeded { max } => {
                write!(f, "待执行命令队列已满（最大 {} 条）", max)
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到指定轨道：{}", track_id)
            }
            Self::SceneNotFound { scene_id } => {
                write!(f, "未找到指定场景：{}", scene_id)
            }
            Self::ClipNotFound { track_id, scene_id } => {
                write!(f, "未找到片段槽位：轨道 {} / 场景 {}", track_id, scene_id)
            }
            Self::DuplicateTrack { track_id } => {
                write!(f, "轨道编号重复：{}", track_id)
            }
            Self::DuplicateScene { scene_id } => {
                write!(f, "场景编号重复：{}", scene_id)
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号无效：{}/{}", numerator, denominator)
            }
            Self::InvalidTempo { bpm } => {
                write!(f, "速度值无效：{} BPM", bpm)
            }
            Self::InvalidLoopRegion {
                start_tick,
                end_tick,
            } => {
                write!(f, "循环区间无效：起始 {} / 结束 {}", start_tick, end_tick)
            }
            Self::InvalidClipLength { length_ticks } => {
                write!(f, "片段长度无效：{} tick", length_ticks)
            }
            Self::InvalidQuantizeTicks { ticks } => {
                write!(f, "自定义量化 tick 无效：{}", ticks)
            }
            Self::InvalidFollowWeight { weight, max } => {
                write!(f, "Follow Action 权重无效：{}（允许 0..={}）", weight, max)
            }
            Self::InvalidNameLength { len, max } => {
                write!(f, "名称长度无效：{}（允许 1..={}）", len, max)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "触发力度无效：{}", velocity)
            }
            Self::InvalidVolumeDb { volume_db } => {
                write!(f, "轨道音量无效：{} dB", volume_db)
            }
            Self::InvalidFollowChainDepth { depth, max } => {
                write!(f, "Follow Action 链深度无效：{}（最大 {}）", depth, max)
            }
            Self::TransportBackward {
                current_tick,
                target_tick,
            } => {
                write!(
                    f,
                    "走带时钟禁止回退：当前 {} tick，目标 {} tick",
                    current_tick, target_tick
                )
            }
            Self::StopButtonDisabled { track_id, scene_id } => {
                write!(
                    f,
                    "槽位已禁用停止按钮：轨道 {} / 场景 {}",
                    track_id, scene_id
                )
            }
            Self::TrackStopDisabled { track_id } => {
                write!(f, "轨道已禁用停止控制：{}", track_id)
            }
            Self::SlotMuted { track_id, scene_id } => {
                write!(
                    f,
                    "槽位已静音，无法触发：轨道 {} / 场景 {}",
                    track_id, scene_id
                )
            }
            Self::GateNotSupported { track_id, scene_id } => {
                write!(
                    f,
                    "槽位未启用 Gate 模式：轨道 {} / 场景 {}",
                    track_id, scene_id
                )
            }
            Self::FollowActionLoopGuard {
                track_id,
                scene_id,
                depth,
            } => {
                write!(
                    f,
                    "Follow Action 触发链超过安全深度：轨道 {} / 场景 {} / 深度 {}",
                    track_id, scene_id, depth
                )
            }
            Self::EmptyScene { scene_id } => {
                write!(f, "场景没有任何可触发槽位：{}", scene_id)
            }
            Self::StateInvariantViolation { detail } => {
                write!(f, "状态机不变量异常：{}", detail)
            }
        }
    }
}

impl std::error::Error for LauncherError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SceneId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CommandId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlotCoord {
    pub track_id: TrackId,
    pub scene_id: SceneId,
}

impl SlotCoord {
    pub fn new(track_id: TrackId, scene_id: SceneId) -> Self {
        Self { track_id, scene_id }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, LauncherError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator < MIN_NUMERATOR || numerator > MAX_NUMERATOR || !valid_denom {
            return Err(LauncherError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn ticks_per_beat(self) -> u64 {
        let scaled = (TICKS_PER_BEAT.saturating_mul(4)) / u64::from(self.denominator);
        if scaled == 0 { TICKS_PER_BEAT } else { scaled }
    }

    pub fn ticks_per_bar(self) -> u64 {
        self.ticks_per_beat()
            .saturating_mul(u64::from(self.numerator))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalPos {
    pub tick: u64,
}

impl MusicalPos {
    pub fn from_tick(tick: u64) -> Self {
        Self { tick }
    }

    pub fn to_bar_beat_tick(self, time_sig: TimeSignature) -> (u64, u64, u64) {
        let bar_ticks = time_sig.ticks_per_bar();
        let beat_ticks = time_sig.ticks_per_beat();
        let bar = self.tick / bar_ticks;
        let rem_bar = self.tick % bar_ticks;
        let beat = rem_bar / beat_ticks;
        let rem_tick = rem_bar % beat_ticks;
        (bar + 1, beat + 1, rem_tick)
    }

    pub fn beat_fraction(self, time_sig: TimeSignature) -> f64 {
        let beat_ticks = time_sig.ticks_per_beat() as f64;
        (self.tick % time_sig.ticks_per_beat()) as f64 / beat_ticks
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopRegion {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl LoopRegion {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, LauncherError> {
        if end_tick <= start_tick {
            return Err(LauncherError::InvalidLoopRegion {
                start_tick,
                end_tick,
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn len_ticks(self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn wrap_phase(self, raw_phase_tick: u64) -> u64 {
        let len = self.len_ticks();
        if len == 0 {
            return 0;
        }
        raw_phase_tick % len
    }

    pub fn absolute_tick_from_phase(self, phase_offset_tick: u64) -> u64 {
        self.start_tick
            .saturating_add(self.wrap_phase(phase_offset_tick))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportSnapshot {
    pub tick: u64,
    pub tempo_bpm: f64,
    pub time_sig: TimeSignature,
    pub playing: bool,
    pub cycle: u64,
}

impl TransportSnapshot {
    pub fn new(tempo_bpm: f64, time_sig: TimeSignature) -> Result<Self, LauncherError> {
        validate_tempo(tempo_bpm)?;
        Ok(Self {
            tick: 0,
            tempo_bpm,
            time_sig,
            playing: true,
            cycle: 0,
        })
    }

    pub fn bar_index(self) -> u64 {
        self.tick / self.time_sig.ticks_per_bar()
    }

    pub fn beat_in_bar(self) -> u64 {
        let rem = self.tick % self.time_sig.ticks_per_bar();
        rem / self.time_sig.ticks_per_beat()
    }

    pub fn ticks_to_ms(self, ticks: u64) -> f64 {
        let beats = ticks as f64 / TICKS_PER_BEAT as f64;
        (beats * 60_000.0) / self.tempo_bpm
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeGrid {
    None,
    EightBars,
    FourBars,
    TwoBars,
    OneBar,
    HalfBar,
    QuarterNote,
    EighthNote,
    SixteenthNote,
    TripletEighth,
    TripletSixteenth,
    CustomTicks(u64),
}

impl QuantizeGrid {
    pub fn validate(self) -> Result<(), LauncherError> {
        if let Self::CustomTicks(ticks) = self {
            if ticks == 0 {
                return Err(LauncherError::InvalidQuantizeTicks { ticks });
            }
        }
        Ok(())
    }

    pub fn to_ticks(self, time_sig: TimeSignature) -> u64 {
        let bar = time_sig.ticks_per_bar();
        let beat = time_sig.ticks_per_beat();
        match self {
            Self::None => 0,
            Self::EightBars => bar.saturating_mul(8),
            Self::FourBars => bar.saturating_mul(4),
            Self::TwoBars => bar.saturating_mul(2),
            Self::OneBar => bar,
            Self::HalfBar => (bar / 2).max(1),
            Self::QuarterNote => beat.max(1),
            Self::EighthNote => (beat / 2).max(1),
            Self::SixteenthNote => (beat / 4).max(1),
            Self::TripletEighth => (beat / 3).max(1),
            Self::TripletSixteenth => (beat / 6).max(1),
            Self::CustomTicks(t) => t.max(1),
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无量化",
            Self::EightBars => "8小节",
            Self::FourBars => "4小节",
            Self::TwoBars => "2小节",
            Self::OneBar => "1小节",
            Self::HalfBar => "1/2小节",
            Self::QuarterNote => "1/4音符",
            Self::EighthNote => "1/8音符",
            Self::SixteenthNote => "1/16音符",
            Self::TripletEighth => "1/8三连音",
            Self::TripletSixteenth => "1/16三连音",
            Self::CustomTicks(_) => "自定义Tick",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeResolution {
    GlobalDefault,
    Override(QuantizeGrid),
}

impl QuantizeResolution {
    pub fn resolve(self, fallback: QuantizeGrid) -> QuantizeGrid {
        match self {
            Self::GlobalDefault => fallback,
            Self::Override(grid) => grid,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizeWindow {
    pub trigger_tick: u64,
    pub fire_tick: u64,
    pub grid_ticks: u64,
    pub lookahead_ticks: u64,
    pub early_latch_ticks: u64,
    pub wait_ticks: u64,
    pub exact_boundary: bool,
    pub latched_current_boundary: bool,
}

pub fn compute_quantize_window(
    current_tick: u64,
    grid: QuantizeGrid,
    time_sig: TimeSignature,
    lookahead_ticks: u64,
    early_latch_ticks: u64,
) -> Result<QuantizeWindow, LauncherError> {
    grid.validate()?;
    let grid_ticks = grid.to_ticks(time_sig);
    if grid_ticks == 0 {
        return Ok(QuantizeWindow {
            trigger_tick: current_tick,
            fire_tick: current_tick,
            grid_ticks: 0,
            lookahead_ticks,
            early_latch_ticks,
            wait_ticks: 0,
            exact_boundary: true,
            latched_current_boundary: true,
        });
    }

    let effective_tick = current_tick.saturating_add(lookahead_ticks);
    let rem = effective_tick % grid_ticks;
    if rem == 0 {
        return Ok(QuantizeWindow {
            trigger_tick: current_tick,
            fire_tick: effective_tick,
            grid_ticks,
            lookahead_ticks,
            early_latch_ticks,
            wait_ticks: effective_tick.saturating_sub(current_tick),
            exact_boundary: true,
            latched_current_boundary: true,
        });
    }

    let dist_to_prev = rem;
    let dist_to_next = grid_ticks.saturating_sub(rem);
    let latched = early_latch_ticks > 0 && dist_to_prev <= early_latch_ticks;
    let fire_tick = if latched {
        current_tick
    } else {
        effective_tick.saturating_add(dist_to_next)
    };

    Ok(QuantizeWindow {
        trigger_tick: current_tick,
        fire_tick,
        grid_ticks,
        lookahead_ticks,
        early_latch_ticks,
        wait_ticks: fire_tick.saturating_sub(current_tick),
        exact_boundary: false,
        latched_current_boundary: latched,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClipLaunchSpec {
    pub launch_mode: LaunchMode,
    pub quantize: QuantizeResolution,
    pub legato_enabled: bool,
    pub legato_anchor_tick: u64,
    pub velocity_sensitive: bool,
    pub velocity_scale: f64,
    pub reset_on_retrigger: bool,
}

impl ClipLaunchSpec {
    pub fn default_trigger() -> Self {
        Self {
            launch_mode: LaunchMode::Trigger,
            quantize: QuantizeResolution::GlobalDefault,
            legato_enabled: false,
            legato_anchor_tick: 0,
            velocity_sensitive: true,
            velocity_scale: 1.0,
            reset_on_retrigger: true,
        }
    }

    pub fn legato(mut self, enabled: bool) -> Self {
        self.legato_enabled = enabled;
        self
    }

    pub fn with_mode(mut self, mode: LaunchMode) -> Self {
        self.launch_mode = mode;
        self
    }

    pub fn with_quantize(mut self, quantize: QuantizeResolution) -> Self {
        self.quantize = quantize;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicRng {
    state: u64,
    draws: u64,
}

impl DeterministicRng {
    pub fn new(seed: u64) -> Self {
        let initial = if seed == 0 { DEFAULT_RNG_SEED } else { seed };
        Self {
            state: initial,
            draws: 0,
        }
    }

    pub fn reseed(&mut self, seed: u64) {
        self.state = if seed == 0 { DEFAULT_RNG_SEED } else { seed };
        self.draws = 0;
    }

    pub fn state(self) -> u64 {
        self.state
    }

    pub fn draws(self) -> u64 {
        self.draws
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(SPLITMIX_INCREMENT);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(SPLITMIX_MULT_A);
        z = (z ^ (z >> 27)).wrapping_mul(SPLITMIX_MULT_B);
        self.draws = self.draws.saturating_add(1);
        z ^ (z >> 31)
    }

    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    pub fn next_bounded_u32(&mut self, bound: u32) -> u32 {
        if bound <= 1 {
            return 0;
        }
        let raw = self.next_u64();
        (raw % u64::from(bound)) as u32
    }

    pub fn next_unit_f64(&mut self) -> f64 {
        let shifted = self.next_u64() >> 11;
        (shifted as f64) * (1.0 / ((1u64 << 53) as f64))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionKind {
    None,
    Stop,
    PlayAgain,
    PreviousClip,
    NextClip,
    FirstClip,
    LastClip,
    AnyClip,
    OtherClip,
    JumpToScene(SceneId),
    TriggerRelative(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionSlot {
    pub action: FollowActionKind,
    pub weight: u32,
}

impl FollowActionSlot {
    pub fn new(action: FollowActionKind, weight: u32) -> Result<Self, LauncherError> {
        if weight > MAX_WEIGHT {
            return Err(LauncherError::InvalidFollowWeight {
                weight,
                max: MAX_WEIGHT,
            });
        }
        Ok(Self { action, weight })
    }

    pub fn disabled() -> Self {
        Self {
            action: FollowActionKind::None,
            weight: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionTiming {
    ClipLength,
    Beats(u32),
    Bars(u32),
    Ticks(u64),
}

impl FollowActionTiming {
    pub fn to_ticks(self, clip_length_ticks: u64, time_sig: TimeSignature) -> u64 {
        match self {
            Self::ClipLength => clip_length_ticks.max(1),
            Self::Beats(beats) => time_sig
                .ticks_per_beat()
                .saturating_mul(u64::from(beats.max(1))),
            Self::Bars(bars) => time_sig
                .ticks_per_bar()
                .saturating_mul(u64::from(bars.max(1))),
            Self::Ticks(ticks) => ticks.max(1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionSpec {
    pub enabled: bool,
    pub timing: FollowActionTiming,
    pub chance_a: FollowActionSlot,
    pub chance_b: FollowActionSlot,
    pub linked_to_clip_length: bool,
    pub max_chain_depth: u16,
    pub respect_quantize: bool,
    pub stop_on_missing_target: bool,
}

impl FollowActionSpec {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            timing: FollowActionTiming::ClipLength,
            chance_a: FollowActionSlot::disabled(),
            chance_b: FollowActionSlot::disabled(),
            linked_to_clip_length: true,
            max_chain_depth: MAX_FOLLOW_CHAIN_DEPTH,
            respect_quantize: false,
            stop_on_missing_target: true,
        }
    }

    pub fn new(
        timing: FollowActionTiming,
        chance_a: FollowActionSlot,
        chance_b: FollowActionSlot,
        max_chain_depth: u16,
    ) -> Result<Self, LauncherError> {
        if max_chain_depth == 0 || max_chain_depth > MAX_FOLLOW_CHAIN_DEPTH {
            return Err(LauncherError::InvalidFollowChainDepth {
                depth: max_chain_depth,
                max: MAX_FOLLOW_CHAIN_DEPTH,
            });
        }
        Ok(Self {
            enabled: true,
            timing,
            chance_a,
            chance_b,
            linked_to_clip_length: matches!(timing, FollowActionTiming::ClipLength),
            max_chain_depth,
            respect_quantize: false,
            stop_on_missing_target: true,
        })
    }

    pub fn total_weight(self) -> u32 {
        self.chance_a.weight.saturating_add(self.chance_b.weight)
    }

    pub fn validate(self) -> Result<(), LauncherError> {
        if self.chance_a.weight > MAX_WEIGHT {
            return Err(LauncherError::InvalidFollowWeight {
                weight: self.chance_a.weight,
                max: MAX_WEIGHT,
            });
        }
        if self.chance_b.weight > MAX_WEIGHT {
            return Err(LauncherError::InvalidFollowWeight {
                weight: self.chance_b.weight,
                max: MAX_WEIGHT,
            });
        }
        if self.enabled
            && (self.max_chain_depth == 0 || self.max_chain_depth > MAX_FOLLOW_CHAIN_DEPTH)
        {
            return Err(LauncherError::InvalidFollowChainDepth {
                depth: self.max_chain_depth,
                max: MAX_FOLLOW_CHAIN_DEPTH,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowBranch {
    PrimaryA,
    SecondaryB,
    Disabled,
    FallbackStop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionDecision {
    pub source: SlotCoord,
    pub selected_action: FollowActionKind,
    pub branch: FollowBranch,
    pub roll_value: u32,
    pub total_weight: u32,
    pub target: Option<SlotCoord>,
    pub fire_tick: u64,
    pub chain_depth: u16,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotState {
    Empty,
    Stopped,
    QueuedPlay {
        fire_tick: u64,
        command_id: CommandId,
        legato_phase_tick: u64,
    },
    Playing {
        start_tick: u64,
        phase_offset_tick: u64,
        loop_count: u64,
        chain_depth: u16,
        next_follow_tick: Option<u64>,
    },
    QueuedStop {
        fire_tick: u64,
        command_id: CommandId,
    },
    StopDisabled,
}

impl SlotState {
    pub fn is_playing(self) -> bool {
        matches!(self, Self::Playing { .. })
    }

    pub fn is_queued(self) -> bool {
        matches!(self, Self::QueuedPlay { .. } | Self::QueuedStop { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipSpec {
    pub id: ClipId,
    pub name: String,
    pub length_ticks: u64,
    pub loop_region: LoopRegion,
    pub looping: bool,
    pub launch_spec: ClipLaunchSpec,
    pub follow_action: FollowActionSpec,
    pub muted: bool,
    pub color_index: u16,
}

impl ClipSpec {
    pub fn new(
        id: ClipId,
        name: &str,
        length_ticks: u64,
        looping: bool,
    ) -> Result<Self, LauncherError> {
        validate_name(name)?;
        if length_ticks < MIN_CLIP_LENGTH_TICKS || length_ticks > MAX_CLIP_LENGTH_TICKS {
            return Err(LauncherError::InvalidClipLength { length_ticks });
        }
        let loop_region = LoopRegion::new(0, length_ticks)?;
        Ok(Self {
            id,
            name: name.to_string(),
            length_ticks,
            loop_region,
            looping,
            launch_spec: ClipLaunchSpec::default_trigger(),
            follow_action: FollowActionSpec::disabled(),
            muted: false,
            color_index: 0,
        })
    }

    pub fn with_loop_region(mut self, region: LoopRegion) -> Result<Self, LauncherError> {
        if region.end_tick > self.length_ticks {
            return Err(LauncherError::InvalidLoopRegion {
                start_tick: region.start_tick,
                end_tick: region.end_tick,
            });
        }
        self.loop_region = region;
        Ok(self)
    }

    pub fn with_launch_spec(mut self, spec: ClipLaunchSpec) -> Result<Self, LauncherError> {
        if let QuantizeResolution::Override(grid) = spec.quantize {
            grid.validate()?;
        }
        self.launch_spec = spec;
        Ok(self)
    }

    pub fn with_follow_action(mut self, spec: FollowActionSpec) -> Result<Self, LauncherError> {
        spec.validate()?;
        self.follow_action = spec;
        Ok(self)
    }

    pub fn with_color_index(mut self, color_index: u16) -> Self {
        self.color_index = color_index;
        self
    }

    pub fn with_muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixSlot {
    pub coord: SlotCoord,
    pub clip: Option<ClipSpec>,
    pub stop_button_enabled: bool,
    pub state: SlotState,
    pub last_played_tick: Option<u64>,
    pub trigger_count: u64,
    pub last_velocity: f64,
}

impl MatrixSlot {
    pub fn empty(coord: SlotCoord, stop_button_enabled: bool) -> Self {
        let state = if stop_button_enabled {
            SlotState::Empty
        } else {
            SlotState::StopDisabled
        };
        Self {
            coord,
            clip: None,
            stop_button_enabled,
            state,
            last_played_tick: None,
            trigger_count: 0,
            last_velocity: 1.0,
        }
    }

    pub fn has_clip(&self) -> bool {
        self.clip.is_some()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackChannelSpec {
    pub id: TrackId,
    pub name: String,
    pub default_quantize: QuantizeGrid,
    pub stop_button_enabled: bool,
    pub exclusive_arm: bool,
    pub muted: bool,
    pub soloed: bool,
    pub volume_db: f64,
    pub active_scene: Option<SceneId>,
    pub pending_command_id: Option<CommandId>,
    pub last_phase_offset_tick: u64,
}

impl TrackChannelSpec {
    pub fn new(id: TrackId, name: &str) -> Result<Self, LauncherError> {
        validate_name(name)?;
        Ok(Self {
            id,
            name: name.to_string(),
            default_quantize: QuantizeGrid::OneBar,
            stop_button_enabled: true,
            exclusive_arm: false,
            muted: false,
            soloed: false,
            volume_db: 0.0,
            active_scene: None,
            pending_command_id: None,
            last_phase_offset_tick: 0,
        })
    }

    pub fn with_quantize(mut self, grid: QuantizeGrid) -> Result<Self, LauncherError> {
        grid.validate()?;
        self.default_quantize = grid;
        Ok(self)
    }

    pub fn with_stop_button(mut self, enabled: bool) -> Self {
        self.stop_button_enabled = enabled;
        self
    }

    pub fn with_volume_db(mut self, volume_db: f64) -> Result<Self, LauncherError> {
        if !volume_db.is_finite() || volume_db < MIN_VOLUME_DB || volume_db > MAX_VOLUME_DB {
            return Err(LauncherError::InvalidVolumeDb {
                volume_db: format!("{:.2}", volume_db),
            });
        }
        self.volume_db = volume_db;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneSpec {
    pub id: SceneId,
    pub name: String,
    pub tempo_override_bpm: Option<f64>,
    pub time_sig_override: Option<TimeSignature>,
    pub launch_quantize: QuantizeResolution,
    pub follow_enabled: bool,
    pub order_index: usize,
}

impl SceneSpec {
    pub fn new(id: SceneId, name: &str, order_index: usize) -> Result<Self, LauncherError> {
        validate_name(name)?;
        Ok(Self {
            id,
            name: name.to_string(),
            tempo_override_bpm: None,
            time_sig_override: None,
            launch_quantize: QuantizeResolution::GlobalDefault,
            follow_enabled: true,
            order_index,
        })
    }

    pub fn with_tempo_override(mut self, bpm: f64) -> Result<Self, LauncherError> {
        validate_tempo(bpm)?;
        self.tempo_override_bpm = Some(bpm);
        Ok(self)
    }

    pub fn with_time_sig_override(mut self, time_sig: TimeSignature) -> Self {
        self.time_sig_override = Some(time_sig);
        self
    }

    pub fn with_quantize(mut self, quantize: QuantizeResolution) -> Result<Self, LauncherError> {
        if let QuantizeResolution::Override(grid) = quantize {
            grid.validate()?;
        }
        self.launch_quantize = quantize;
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PendingTrackActionKind {
    LaunchClip {
        scene_id: SceneId,
        clip_id: ClipId,
        legato_phase_tick: u64,
        velocity: f64,
        from_follow: bool,
        chain_depth: u16,
    },
    StopTrack {
        source_scene_id: Option<SceneId>,
        from_scene_launch: bool,
    },
    ReleaseGate {
        scene_id: SceneId,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct PendingTrackAction {
    pub command_id: CommandId,
    pub track_id: TrackId,
    pub requested_tick: u64,
    pub fire_tick: u64,
    pub window: QuantizeWindow,
    pub kind: PendingTrackActionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LauncherEventKind {
    ClipQueued,
    ClipLaunched,
    ClipRetriggered,
    ClipStopped,
    ClipGatedOff,
    SceneLaunched,
    TrackStopQueued,
    TrackStopped,
    GlobalStopQueued,
    GlobalStopped,
    FollowActionEvaluated,
    FollowActionScheduled,
    FollowActionSkipped,
    LegatoPhaseSynced,
    TransportAdvanced,
    TempoChanged,
    TimeSigChanged,
    PendingCancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherEvent {
    pub seq: u64,
    pub tick: u64,
    pub track_id: Option<TrackId>,
    pub scene_id: Option<SceneId>,
    pub clip_id: Option<ClipId>,
    pub kind: LauncherEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LauncherDiagnostics {
    pub track_count: usize,
    pub scene_count: usize,
    pub occupied_slot_count: usize,
    pub playing_track_count: usize,
    pub queued_command_count: usize,
    pub total_triggers: u64,
    pub total_stops: u64,
    pub total_scene_launches: u64,
    pub total_follow_evaluations: u64,
    pub total_follow_executions: u64,
    pub total_legato_syncs: u64,
    pub max_chain_depth_observed: u16,
    pub event_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixValidationReport {
    pub is_valid: bool,
    pub issues: Vec<String>,
    pub warnings: Vec<String>,
    pub checked_tracks: usize,
    pub checked_scenes: usize,
    pub checked_slots: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackSnapshotRow {
    pub track_id: TrackId,
    pub name: String,
    pub active_scene: Option<SceneId>,
    pub active_clip_id: Option<ClipId>,
    pub active_phase_tick: u64,
    pub pending_fire_tick: Option<u64>,
    pub muted: bool,
    pub soloed: bool,
    pub stop_button_enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LauncherSnapshot {
    pub transport: TransportSnapshot,
    pub global_quantize: QuantizeGrid,
    pub lookahead_ticks: u64,
    pub early_latch_ticks: u64,
    pub tracks: Vec<TrackSnapshotRow>,
    pub diagnostics: LauncherDiagnostics,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneLaunchSummary {
    pub scene_id: SceneId,
    pub queued_clips: Vec<SlotCoord>,
    pub queued_stops: Vec<TrackId>,
    pub skipped_tracks: Vec<TrackId>,
    pub tempo_applied: Option<u64>,
    pub time_sig_applied: Option<TimeSignature>,
}

pub struct ClipLauncherEngine {
    tracks: BTreeMap<TrackId, TrackChannelSpec>,
    track_order: Vec<TrackId>,
    scenes: BTreeMap<SceneId, SceneSpec>,
    scene_order: Vec<SceneId>,
    slots: BTreeMap<SlotCoord, MatrixSlot>,
    global_quantize: QuantizeGrid,
    lookahead_ticks: u64,
    early_latch_ticks: u64,
    transport: TransportSnapshot,
    rng: DeterministicRng,
    pending_commands: BTreeMap<CommandId, PendingTrackAction>,
    event_log: Vec<LauncherEvent>,
    next_command_id: u64,
    next_event_seq: u64,
    total_triggers: u64,
    total_stops: u64,
    total_scene_launches: u64,
    total_follow_evaluations: u64,
    total_follow_executions: u64,
    total_legato_syncs: u64,
    max_chain_depth_observed: u16,
}

impl ClipLauncherEngine {
    pub fn new(
        tempo_bpm: f64,
        time_sig: TimeSignature,
        global_quantize: QuantizeGrid,
        seed: u64,
    ) -> Result<Self, LauncherError> {
        global_quantize.validate()?;
        let transport = TransportSnapshot::new(tempo_bpm, time_sig)?;
        Ok(Self {
            tracks: BTreeMap::new(),
            track_order: Vec::new(),
            scenes: BTreeMap::new(),
            scene_order: Vec::new(),
            slots: BTreeMap::new(),
            global_quantize,
            lookahead_ticks: DEFAULT_LOOKAHEAD_TICKS,
            early_latch_ticks: DEFAULT_EARLY_LATCH_TICKS,
            transport,
            rng: DeterministicRng::new(seed),
            pending_commands: BTreeMap::new(),
            event_log: Vec::new(),
            next_command_id: 1,
            next_event_seq: 1,
            total_triggers: 0,
            total_stops: 0,
            total_scene_launches: 0,
            total_follow_evaluations: 0,
            total_follow_executions: 0,
            total_legato_syncs: 0,
            max_chain_depth_observed: 0,
        })
    }

    pub fn transport(&self) -> TransportSnapshot {
        self.transport
    }

    pub fn global_quantize(&self) -> QuantizeGrid {
        self.global_quantize
    }

    pub fn set_global_quantize(&mut self, grid: QuantizeGrid) -> Result<(), LauncherError> {
        grid.validate()?;
        self.global_quantize = grid;
        Ok(())
    }

    pub fn set_timing_windows(
        &mut self,
        lookahead_ticks: u64,
        early_latch_ticks: u64,
    ) -> Result<(), LauncherError> {
        self.lookahead_ticks = lookahead_ticks;
        self.early_latch_ticks = early_latch_ticks;
        Ok(())
    }

    pub fn reseed_rng(&mut self, seed: u64) {
        self.rng.reseed(seed);
    }

    pub fn rng_state(&self) -> u64 {
        self.rng.state()
    }

    pub fn add_track(&mut self, track: TrackChannelSpec) -> Result<(), LauncherError> {
        if self.tracks.contains_key(&track.id) {
            return Err(LauncherError::DuplicateTrack {
                track_id: track.id.0,
            });
        }
        if self.tracks.len() >= MAX_TRACKS {
            return Err(LauncherError::TrackLimitExceeded { max: MAX_TRACKS });
        }
        let track_id = track.id;
        let stop_enabled = track.stop_button_enabled;
        self.tracks.insert(track_id, track);
        self.track_order.push(track_id);
        for scene_id in &self.scene_order {
            let coord = SlotCoord::new(track_id, *scene_id);
            self.slots
                .entry(coord)
                .or_insert_with(|| MatrixSlot::empty(coord, stop_enabled));
        }
        Ok(())
    }

    pub fn add_scene(&mut self, mut scene: SceneSpec) -> Result<(), LauncherError> {
        if self.scenes.contains_key(&scene.id) {
            return Err(LauncherError::DuplicateScene {
                scene_id: scene.id.0,
            });
        }
        if self.scenes.len() >= MAX_SCENES {
            return Err(LauncherError::SceneLimitExceeded { max: MAX_SCENES });
        }
        scene.order_index = self.scene_order.len();
        let scene_id = scene.id;
        self.scenes.insert(scene_id, scene);
        self.scene_order.push(scene_id);
        for track_id in &self.track_order {
            let stop_enabled = self
                .tracks
                .get(track_id)
                .map(|t| t.stop_button_enabled)
                .unwrap_or(true);
            let coord = SlotCoord::new(*track_id, scene_id);
            self.slots
                .entry(coord)
                .or_insert_with(|| MatrixSlot::empty(coord, stop_enabled));
        }
        Ok(())
    }

    pub fn reorder_scene(
        &mut self,
        scene_id: SceneId,
        new_index: usize,
    ) -> Result<(), LauncherError> {
        let Some(pos) = self.scene_order.iter().position(|id| *id == scene_id) else {
            return Err(LauncherError::SceneNotFound {
                scene_id: scene_id.0,
            });
        };
        let target = new_index.min(self.scene_order.len().saturating_sub(1));
        let item = self.scene_order.remove(pos);
        self.scene_order.insert(target, item);
        for (idx, id) in self.scene_order.iter().enumerate() {
            if let Some(scene) = self.scenes.get_mut(id) {
                scene.order_index = idx;
            }
        }
        Ok(())
    }

    pub fn set_slot_clip(&mut self, coord: SlotCoord, clip: ClipSpec) -> Result<(), LauncherError> {
        self.ensure_coord_exists(coord)?;
        if let Some(slot) = self.slots.get_mut(&coord) {
            slot.clip = Some(clip);
            if !slot.state.is_playing() && !slot.state.is_queued() {
                slot.state = SlotState::Stopped;
            }
        }
        Ok(())
    }

    pub fn clear_slot_clip(&mut self, coord: SlotCoord) -> Result<(), LauncherError> {
        self.ensure_coord_exists(coord)?;
        let was_active = self
            .tracks
            .get(&coord.track_id)
            .and_then(|t| t.active_scene)
            == Some(coord.scene_id);
        if was_active {
            self.finish_stop_track_immediate(coord.track_id, Some(coord.scene_id), false);
        }
        if let Some(slot) = self.slots.get_mut(&coord) {
            slot.clip = None;
            slot.state = if slot.stop_button_enabled {
                SlotState::Empty
            } else {
                SlotState::StopDisabled
            };
        }
        Ok(())
    }

    pub fn set_slot_stop_button(
        &mut self,
        coord: SlotCoord,
        enabled: bool,
    ) -> Result<(), LauncherError> {
        self.ensure_coord_exists(coord)?;
        if let Some(slot) = self.slots.get_mut(&coord) {
            slot.stop_button_enabled = enabled;
            if slot.clip.is_none() {
                slot.state = if enabled {
                    SlotState::Empty
                } else {
                    SlotState::StopDisabled
                };
            }
        }
        Ok(())
    }

    pub fn set_track_muted(&mut self, track_id: TrackId, muted: bool) -> Result<(), LauncherError> {
        let Some(track) = self.tracks.get_mut(&track_id) else {
            return Err(LauncherError::TrackNotFound {
                track_id: track_id.0,
            });
        };
        track.muted = muted;
        Ok(())
    }

    pub fn set_track_soloed(
        &mut self,
        track_id: TrackId,
        soloed: bool,
    ) -> Result<(), LauncherError> {
        let Some(track) = self.tracks.get_mut(&track_id) else {
            return Err(LauncherError::TrackNotFound {
                track_id: track_id.0,
            });
        };
        track.soloed = soloed;
        Ok(())
    }

    pub fn is_track_audible(&self, track_id: TrackId) -> bool {
        let any_solo = self.tracks.values().any(|t| t.soloed);
        let Some(track) = self.tracks.get(&track_id) else {
            return false;
        };
        if any_solo {
            track.soloed && !track.muted
        } else {
            !track.muted
        }
    }

    pub fn slot_state(&self, coord: SlotCoord) -> Result<SlotState, LauncherError> {
        self.ensure_coord_exists(coord)?;
        match self.slots.get(&coord) {
            Some(slot) => Ok(slot.state),
            None => Err(LauncherError::ClipNotFound {
                track_id: coord.track_id.0,
                scene_id: coord.scene_id.0,
            }),
        }
    }

    pub fn active_clip_on_track(&self, track_id: TrackId) -> Option<(SceneId, ClipId, u64)> {
        let track = self.tracks.get(&track_id)?;
        let scene_id = track.active_scene?;
        let slot = self.slots.get(&SlotCoord::new(track_id, scene_id))?;
        let clip = slot.clip.as_ref()?;
        let phase = match slot.state {
            SlotState::Playing {
                start_tick,
                phase_offset_tick,
                ..
            } => {
                let elapsed = self.transport.tick.saturating_sub(start_tick);
                clip.loop_region
                    .wrap_phase(phase_offset_tick.saturating_add(elapsed))
            }
            _ => 0,
        };
        Some((scene_id, clip.id, phase))
    }

    pub fn compute_legato_phase(
        &self,
        track_id: TrackId,
        target_clip: &ClipSpec,
    ) -> Result<u64, LauncherError> {
        if !target_clip.launch_spec.legato_enabled {
            return Ok(0);
        }
        let Some(track) = self.tracks.get(&track_id) else {
            return Err(LauncherError::TrackNotFound {
                track_id: track_id.0,
            });
        };
        let Some(active_scene_id) = track.active_scene else {
            let anchor = target_clip.launch_spec.legato_anchor_tick;
            return Ok(target_clip.loop_region.wrap_phase(anchor));
        };
        let active_coord = SlotCoord::new(track_id, active_scene_id);
        let Some(active_slot) = self.slots.get(&active_coord) else {
            return Ok(0);
        };
        match active_slot.state {
            SlotState::Playing {
                start_tick,
                phase_offset_tick,
                ..
            } => {
                let elapsed = self.transport.tick.saturating_sub(start_tick);
                let continuous = phase_offset_tick.saturating_add(elapsed);
                Ok(target_clip.loop_region.wrap_phase(continuous))
            }
            _ => Ok(target_clip
                .loop_region
                .wrap_phase(track.last_phase_offset_tick)),
        }
    }

    pub fn trigger_clip(
        &mut self,
        track_id: TrackId,
        scene_id: SceneId,
        velocity: f64,
    ) -> Result<CommandId, LauncherError> {
        validate_velocity(velocity)?;
        let coord = SlotCoord::new(track_id, scene_id);
        self.ensure_coord_exists(coord)?;

        let (clip_id, launch_spec, clip_muted, is_currently_playing) = {
            let Some(slot) = self.slots.get(&coord) else {
                return Err(LauncherError::ClipNotFound {
                    track_id: track_id.0,
                    scene_id: scene_id.0,
                });
            };
            let Some(clip) = slot.clip.as_ref() else {
                return Err(LauncherError::ClipNotFound {
                    track_id: track_id.0,
                    scene_id: scene_id.0,
                });
            };
            (
                clip.id,
                clip.launch_spec,
                clip.muted,
                slot.state.is_playing(),
            )
        };

        if clip_muted {
            return Err(LauncherError::SlotMuted {
                track_id: track_id.0,
                scene_id: scene_id.0,
            });
        }

        if matches!(launch_spec.launch_mode, LaunchMode::Toggle) && is_currently_playing {
            return self.stop_track(track_id);
        }

        let effective_quantize = self.resolve_clip_quantize(track_id, scene_id, launch_spec);
        let window = compute_quantize_window(
            self.transport.tick,
            effective_quantize,
            self.transport.time_sig,
            self.lookahead_ticks,
            self.early_latch_ticks,
        )?;

        let legato_phase_tick = match self.slots.get(&coord).and_then(|s| s.clip.as_ref()) {
            Some(clip) => self.compute_legato_phase(track_id, clip)?,
            None => 0,
        };

        let scaled_velocity = if launch_spec.velocity_sensitive {
            (velocity * launch_spec.velocity_scale).clamp(MIN_VELOCITY, MAX_VELOCITY)
        } else {
            MAX_VELOCITY
        };

        let cmd_id = self.enqueue_track_command(
            track_id,
            window,
            PendingTrackActionKind::LaunchClip {
                scene_id,
                clip_id,
                legato_phase_tick,
                velocity: scaled_velocity,
                from_follow: false,
                chain_depth: 0,
            },
        )?;

        if window.fire_tick == self.transport.tick {
            self.process_pending_up_to(self.transport.tick)?;
        }

        Ok(cmd_id)
    }

    pub fn release_clip_gate(
        &mut self,
        track_id: TrackId,
        scene_id: SceneId,
    ) -> Result<CommandId, LauncherError> {
        let coord = SlotCoord::new(track_id, scene_id);
        self.ensure_coord_exists(coord)?;
        let launch_mode = self
            .slots
            .get(&coord)
            .and_then(|s| s.clip.as_ref())
            .map(|c| c.launch_spec.launch_mode)
            .ok_or(LauncherError::ClipNotFound {
                track_id: track_id.0,
                scene_id: scene_id.0,
            })?;

        if !matches!(launch_mode, LaunchMode::Gate) {
            return Err(LauncherError::GateNotSupported {
                track_id: track_id.0,
                scene_id: scene_id.0,
            });
        }

        let effective_quantize = self.resolve_track_quantize(track_id, scene_id);
        let window = compute_quantize_window(
            self.transport.tick,
            effective_quantize,
            self.transport.time_sig,
            self.lookahead_ticks,
            self.early_latch_ticks,
        )?;

        let cmd_id = self.enqueue_track_command(
            track_id,
            window,
            PendingTrackActionKind::ReleaseGate { scene_id },
        )?;

        if window.fire_tick == self.transport.tick {
            self.process_pending_up_to(self.transport.tick)?;
        }

        Ok(cmd_id)
    }

    pub fn stop_track(&mut self, track_id: TrackId) -> Result<CommandId, LauncherError> {
        let Some(track) = self.tracks.get(&track_id) else {
            return Err(LauncherError::TrackNotFound {
                track_id: track_id.0,
            });
        };
        if !track.stop_button_enabled {
            return Err(LauncherError::TrackStopDisabled {
                track_id: track_id.0,
            });
        }
        let grid = track.default_quantize;
        let window = compute_quantize_window(
            self.transport.tick,
            grid,
            self.transport.time_sig,
            self.lookahead_ticks,
            self.early_latch_ticks,
        )?;
        let active_scene = track.active_scene;
        let cmd_id = self.enqueue_track_command(
            track_id,
            window,
            PendingTrackActionKind::StopTrack {
                source_scene_id: active_scene,
                from_scene_launch: false,
            },
        )?;
        self.push_event(
            Some(track_id),
            active_scene,
            None,
            LauncherEventKind::TrackStopQueued,
            format!("计划于 {} tick 停止轨道", window.fire_tick),
        );
        if window.fire_tick == self.transport.tick {
            self.process_pending_up_to(self.transport.tick)?;
        }
        Ok(cmd_id)
    }

    pub fn stop_all_tracks(&mut self) -> Result<Vec<CommandId>, LauncherError> {
        let track_ids = self.track_order.clone();
        let mut command_ids = Vec::new();
        self.push_event(
            None,
            None,
            None,
            LauncherEventKind::GlobalStopQueued,
            "收到全局停止命令".to_string(),
        );
        for track_id in track_ids {
            let stop_enabled = self
                .tracks
                .get(&track_id)
                .map(|t| t.stop_button_enabled)
                .unwrap_or(false);
            if !stop_enabled {
                continue;
            }
            let cmd_id = self.stop_track(track_id)?;
            command_ids.push(cmd_id);
        }
        self.push_event(
            None,
            None,
            None,
            LauncherEventKind::GlobalStopped,
            format!("已为 {} 条轨道下发停止指令", command_ids.len()),
        );
        Ok(command_ids)
    }

    pub fn trigger_scene(
        &mut self,
        scene_id: SceneId,
    ) -> Result<SceneLaunchSummary, LauncherError> {
        let Some(scene) = self.scenes.get(&scene_id).cloned() else {
            return Err(LauncherError::SceneNotFound {
                scene_id: scene_id.0,
            });
        };

        let mut tempo_applied = None;
        if let Some(bpm) = scene.tempo_override_bpm {
            self.transport.tempo_bpm = bpm;
            tempo_applied = Some((bpm * 100.0).round() as u64);
            self.push_event(
                None,
                Some(scene_id),
                None,
                LauncherEventKind::TempoChanged,
                format!("场景切换应用速度：{:.2} BPM", bpm),
            );
        }

        let mut time_sig_applied = None;
        if let Some(ts) = scene.time_sig_override {
            self.transport.time_sig = ts;
            time_sig_applied = Some(ts);
            self.push_event(
                None,
                Some(scene_id),
                None,
                LauncherEventKind::TimeSigChanged,
                format!("场景切换应用拍号：{}/{}", ts.numerator, ts.denominator),
            );
        }

        let scene_grid = scene.launch_quantize.resolve(self.global_quantize);
        let window = compute_quantize_window(
            self.transport.tick,
            scene_grid,
            self.transport.time_sig,
            self.lookahead_ticks,
            self.early_latch_ticks,
        )?;

        let mut queued_clips = Vec::new();
        let mut queued_stops = Vec::new();
        let mut skipped_tracks = Vec::new();

        let track_ids = self.track_order.clone();
        for track_id in track_ids {
            let coord = SlotCoord::new(track_id, scene_id);
            let slot_info = self
                .slots
                .get(&coord)
                .map(|s| (s.clip.clone(), s.stop_button_enabled));
            let Some((clip_opt, stop_enabled)) = slot_info else {
                skipped_tracks.push(track_id);
                continue;
            };
            if let Some(clip) = clip_opt {
                if clip.muted {
                    skipped_tracks.push(track_id);
                    continue;
                }
                let legato_phase_tick = self.compute_legato_phase(track_id, &clip)?;
                self.enqueue_track_command(
                    track_id,
                    window,
                    PendingTrackActionKind::LaunchClip {
                        scene_id,
                        clip_id: clip.id,
                        legato_phase_tick,
                        velocity: MAX_VELOCITY,
                        from_follow: false,
                        chain_depth: 0,
                    },
                )?;
                queued_clips.push(coord);
            } else if stop_enabled
                && self
                    .tracks
                    .get(&track_id)
                    .map(|t| t.stop_button_enabled && t.active_scene.is_some())
                    .unwrap_or(false)
            {
                self.enqueue_track_command(
                    track_id,
                    window,
                    PendingTrackActionKind::StopTrack {
                        source_scene_id: Some(scene_id),
                        from_scene_launch: true,
                    },
                )?;
                queued_stops.push(track_id);
            } else {
                skipped_tracks.push(track_id);
            }
        }

        if queued_clips.is_empty() && queued_stops.is_empty() {
            return Err(LauncherError::EmptyScene {
                scene_id: scene_id.0,
            });
        }

        self.total_scene_launches = self.total_scene_launches.saturating_add(1);
        self.push_event(
            None,
            Some(scene_id),
            None,
            LauncherEventKind::SceneLaunched,
            format!(
                "场景发射：片段 {} 个，停止 {} 条轨道，跳过 {} 条轨道",
                queued_clips.len(),
                queued_stops.len(),
                skipped_tracks.len()
            ),
        );

        if window.fire_tick == self.transport.tick {
            self.process_pending_up_to(self.transport.tick)?;
        }

        Ok(SceneLaunchSummary {
            scene_id,
            queued_clips,
            queued_stops,
            skipped_tracks,
            tempo_applied,
            time_sig_applied,
        })
    }

    pub fn cancel_pending_track(&mut self, track_id: TrackId) -> Result<bool, LauncherError> {
        let Some(track) = self.tracks.get_mut(&track_id) else {
            return Err(LauncherError::TrackNotFound {
                track_id: track_id.0,
            });
        };
        let Some(cmd_id) = track.pending_command_id.take() else {
            return Ok(false);
        };
        if let Some(removed) = self.pending_commands.remove(&cmd_id) {
            self.revert_slot_queued_state(&removed);
            self.push_event(
                Some(track_id),
                None,
                None,
                LauncherEventKind::PendingCancelled,
                format!("取消待执行命令 {}", cmd_id.0),
            );
            return Ok(true);
        }
        Ok(false)
    }

    pub fn cancel_all_pending(&mut self) -> usize {
        let ids: Vec<CommandId> = self.pending_commands.keys().copied().collect();
        let mut count = 0usize;
        for id in ids {
            if let Some(removed) = self.pending_commands.remove(&id) {
                if let Some(track) = self.tracks.get_mut(&removed.track_id) {
                    if track.pending_command_id == Some(id) {
                        track.pending_command_id = None;
                    }
                }
                self.revert_slot_queued_state(&removed);
                count += 1;
            }
        }
        count
    }

    pub fn advance_to_tick(
        &mut self,
        target_tick: u64,
    ) -> Result<Vec<FollowActionDecision>, LauncherError> {
        if target_tick < self.transport.tick {
            return Err(LauncherError::TransportBackward {
                current_tick: self.transport.tick,
                target_tick,
            });
        }
        let mut decisions = Vec::new();

        loop {
            let next_pending_tick = self
                .pending_commands
                .values()
                .map(|c| c.fire_tick)
                .filter(|t| *t <= target_tick)
                .min();
            let next_follow_tick = self.next_due_follow_tick(target_tick);

            let step_tick = match (next_pending_tick, next_follow_tick) {
                (Some(p), Some(f)) => p.min(f),
                (Some(p), None) => p,
                (None, Some(f)) => f,
                (None, None) => break,
            };

            self.transport.tick = step_tick;
            self.transport.cycle = self.transport.cycle.saturating_add(1);
            self.process_pending_up_to(step_tick)?;
            let step_decisions = self.process_due_follow_actions(step_tick)?;
            decisions.extend(step_decisions);
        }

        self.transport.tick = target_tick;
        self.transport.cycle = self.transport.cycle.saturating_add(1);
        self.update_loop_counts(target_tick);
        self.push_event(
            None,
            None,
            None,
            LauncherEventKind::TransportAdvanced,
            format!("走带推进至 {} tick", target_tick),
        );

        Ok(decisions)
    }

    pub fn resolve_follow_target(
        &mut self,
        source: SlotCoord,
        action: FollowActionKind,
    ) -> Option<SlotCoord> {
        let occupied_scenes = self.occupied_scenes_on_track(source.track_id);
        if occupied_scenes.is_empty() {
            return None;
        }
        let current_pos = occupied_scenes.iter().position(|id| *id == source.scene_id);
        match action {
            FollowActionKind::None | FollowActionKind::Stop => None,
            FollowActionKind::PlayAgain => Some(source),
            FollowActionKind::FirstClip => occupied_scenes
                .first()
                .map(|id| SlotCoord::new(source.track_id, *id)),
            FollowActionKind::LastClip => occupied_scenes
                .last()
                .map(|id| SlotCoord::new(source.track_id, *id)),
            FollowActionKind::PreviousClip => {
                let idx = current_pos?;
                let prev = if idx == 0 {
                    occupied_scenes.len() - 1
                } else {
                    idx - 1
                };
                Some(SlotCoord::new(source.track_id, occupied_scenes[prev]))
            }
            FollowActionKind::NextClip => {
                let idx = current_pos?;
                let next = (idx + 1) % occupied_scenes.len();
                Some(SlotCoord::new(source.track_id, occupied_scenes[next]))
            }
            FollowActionKind::AnyClip => {
                let pick = self.rng.next_bounded_u32(occupied_scenes.len() as u32) as usize;
                Some(SlotCoord::new(source.track_id, occupied_scenes[pick]))
            }
            FollowActionKind::OtherClip => {
                let candidates: Vec<SceneId> = occupied_scenes
                    .into_iter()
                    .filter(|id| *id != source.scene_id)
                    .collect();
                if candidates.is_empty() {
                    return None;
                }
                let pick = self.rng.next_bounded_u32(candidates.len() as u32) as usize;
                Some(SlotCoord::new(source.track_id, candidates[pick]))
            }
            FollowActionKind::JumpToScene(target_scene) => {
                let coord = SlotCoord::new(source.track_id, target_scene);
                if self
                    .slots
                    .get(&coord)
                    .and_then(|s| s.clip.as_ref())
                    .is_some()
                {
                    Some(coord)
                } else {
                    None
                }
            }
            FollowActionKind::TriggerRelative(offset) => {
                let scene_idx = self
                    .scene_order
                    .iter()
                    .position(|id| *id == source.scene_id)?;
                let target_idx = (scene_idx as i64) + i64::from(offset);
                if target_idx < 0 || (target_idx as usize) >= self.scene_order.len() {
                    return None;
                }
                let target_scene = self.scene_order[target_idx as usize];
                let coord = SlotCoord::new(source.track_id, target_scene);
                if self
                    .slots
                    .get(&coord)
                    .and_then(|s| s.clip.as_ref())
                    .is_some()
                {
                    Some(coord)
                } else {
                    None
                }
            }
        }
    }

    pub fn validate_matrix(&self) -> MatrixValidationReport {
        let mut issues = Vec::new();
        let mut warnings = Vec::new();
        let mut seen_orders = BTreeSet::new();

        for scene in self.scenes.values() {
            if !seen_orders.insert(scene.order_index) {
                issues.push(format!(
                    "场景 {} 的排序索引重复：{}",
                    scene.id.0, scene.order_index
                ));
            }
            if let Some(bpm) = scene.tempo_override_bpm {
                if validate_tempo(bpm).is_err() {
                    issues.push(format!("场景 {} 速度覆盖超出范围：{}", scene.id.0, bpm));
                }
            }
        }

        for track in self.tracks.values() {
            if let Some(active_scene) = track.active_scene {
                let coord = SlotCoord::new(track.id, active_scene);
                match self.slots.get(&coord) {
                    Some(slot) if slot.clip.is_some() && slot.state.is_playing() => {}
                    _ => issues.push(format!(
                        "轨道 {} 指向的活动场景 {} 未处于有效播放状态",
                        track.id.0, active_scene.0
                    )),
                }
            }
            if let Some(cmd_id) = track.pending_command_id {
                if !self.pending_commands.contains_key(&cmd_id) {
                    issues.push(format!(
                        "轨道 {} 引用的待执行命令 {} 不存在",
                        track.id.0, cmd_id.0
                    ));
                }
            }
        }

        for slot in self.slots.values() {
            if let Some(clip) = slot.clip.as_ref() {
                if clip.loop_region.end_tick > clip.length_ticks {
                    issues.push(format!(
                        "槽位 ({},{}) 的循环结束点超过片段长度",
                        slot.coord.track_id.0, slot.coord.scene_id.0
                    ));
                }
                if clip.follow_action.enabled && clip.follow_action.total_weight() == 0 {
                    warnings.push(format!(
                        "槽位 ({},{}) 启用了 Follow Action 但总权重为 0",
                        slot.coord.track_id.0, slot.coord.scene_id.0
                    ));
                }
                if clip.muted && slot.state.is_playing() {
                    warnings.push(format!(
                        "槽位 ({},{}) 处于静音且正在播放",
                        slot.coord.track_id.0, slot.coord.scene_id.0
                    ));
                }
            }
        }

        MatrixValidationReport {
            is_valid: issues.is_empty(),
            issues,
            warnings,
            checked_tracks: self.tracks.len(),
            checked_scenes: self.scenes.len(),
            checked_slots: self.slots.len(),
        }
    }

    pub fn diagnostics(&self) -> LauncherDiagnostics {
        let occupied_slot_count = self.slots.values().filter(|s| s.clip.is_some()).count();
        let playing_track_count = self
            .tracks
            .values()
            .filter(|t| t.active_scene.is_some())
            .count();
        LauncherDiagnostics {
            track_count: self.tracks.len(),
            scene_count: self.scenes.len(),
            occupied_slot_count,
            playing_track_count,
            queued_command_count: self.pending_commands.len(),
            total_triggers: self.total_triggers,
            total_stops: self.total_stops,
            total_scene_launches: self.total_scene_launches,
            total_follow_evaluations: self.total_follow_evaluations,
            total_follow_executions: self.total_follow_executions,
            total_legato_syncs: self.total_legato_syncs,
            max_chain_depth_observed: self.max_chain_depth_observed,
            event_count: self.event_log.len(),
        }
    }

    pub fn snapshot(&self) -> LauncherSnapshot {
        let mut rows = Vec::with_capacity(self.track_order.len());
        for track_id in &self.track_order {
            if let Some(track) = self.tracks.get(track_id) {
                let (active_clip_id, active_phase_tick) = match track.active_scene {
                    Some(scene_id) => {
                        let coord = SlotCoord::new(*track_id, scene_id);
                        match self.slots.get(&coord) {
                            Some(slot) => {
                                let clip_id = slot.clip.as_ref().map(|c| c.id);
                                let phase = match (slot.clip.as_ref(), slot.state) {
                                    (
                                        Some(clip),
                                        SlotState::Playing {
                                            start_tick,
                                            phase_offset_tick,
                                            ..
                                        },
                                    ) => {
                                        let elapsed =
                                            self.transport.tick.saturating_sub(start_tick);
                                        clip.loop_region
                                            .wrap_phase(phase_offset_tick.saturating_add(elapsed))
                                    }
                                    _ => 0,
                                };
                                (clip_id, phase)
                            }
                            None => (None, 0),
                        }
                    }
                    None => (None, 0),
                };
                let pending_fire_tick = track
                    .pending_command_id
                    .and_then(|id| self.pending_commands.get(&id))
                    .map(|cmd| cmd.fire_tick);
                rows.push(TrackSnapshotRow {
                    track_id: *track_id,
                    name: track.name.clone(),
                    active_scene: track.active_scene,
                    active_clip_id,
                    active_phase_tick,
                    pending_fire_tick,
                    muted: track.muted,
                    soloed: track.soloed,
                    stop_button_enabled: track.stop_button_enabled,
                });
            }
        }
        LauncherSnapshot {
            transport: self.transport,
            global_quantize: self.global_quantize,
            lookahead_ticks: self.lookahead_ticks,
            early_latch_ticks: self.early_latch_ticks,
            tracks: rows,
            diagnostics: self.diagnostics(),
        }
    }

    pub fn recent_events(&self, limit: usize) -> Vec<LauncherEvent> {
        let len = self.event_log.len();
        let take = limit.min(len);
        self.event_log[len - take..].to_vec()
    }

    pub fn format_status_report(&self) -> String {
        let diag = self.diagnostics();
        let (bar, beat, tick) =
            MusicalPos::from_tick(self.transport.tick).to_bar_beat_tick(self.transport.time_sig);
        format!(
            "发射器状态：位置 {}:{}:{}（{} tick），速度 {:.1} BPM，拍号 {}/{}，全局量化={}，轨道={}，场景={}，播放中={}，排队={}，Follow执行={}",
            bar,
            beat,
            tick,
            self.transport.tick,
            self.transport.tempo_bpm,
            self.transport.time_sig.numerator,
            self.transport.time_sig.denominator,
            self.global_quantize.label_zh(),
            diag.track_count,
            diag.scene_count,
            diag.playing_track_count,
            diag.queued_command_count,
            diag.total_follow_executions
        )
    }

    fn ensure_coord_exists(&self, coord: SlotCoord) -> Result<(), LauncherError> {
        if !self.tracks.contains_key(&coord.track_id) {
            return Err(LauncherError::TrackNotFound {
                track_id: coord.track_id.0,
            });
        }
        if !self.scenes.contains_key(&coord.scene_id) {
            return Err(LauncherError::SceneNotFound {
                scene_id: coord.scene_id.0,
            });
        }
        Ok(())
    }

    fn resolve_clip_quantize(
        &self,
        track_id: TrackId,
        scene_id: SceneId,
        launch_spec: ClipLaunchSpec,
    ) -> QuantizeGrid {
        match launch_spec.quantize {
            QuantizeResolution::Override(grid) => grid,
            QuantizeResolution::GlobalDefault => self.resolve_track_quantize(track_id, scene_id),
        }
    }

    fn resolve_track_quantize(&self, track_id: TrackId, scene_id: SceneId) -> QuantizeGrid {
        if let Some(scene) = self.scenes.get(&scene_id) {
            if let QuantizeResolution::Override(grid) = scene.launch_quantize {
                return grid;
            }
        }
        if let Some(track) = self.tracks.get(&track_id) {
            return track.default_quantize;
        }
        self.global_quantize
    }

    fn enqueue_track_command(
        &mut self,
        track_id: TrackId,
        window: QuantizeWindow,
        kind: PendingTrackActionKind,
    ) -> Result<CommandId, LauncherError> {
        if self.pending_commands.len() >= MAX_PENDING_COMMANDS {
            return Err(LauncherError::PendingLimitExceeded {
                max: MAX_PENDING_COMMANDS,
            });
        }

        if let Some(prev_id) = self
            .tracks
            .get_mut(&track_id)
            .and_then(|t| t.pending_command_id.take())
        {
            if let Some(prev_cmd) = self.pending_commands.remove(&prev_id) {
                self.revert_slot_queued_state(&prev_cmd);
            }
        }

        let cmd_id = CommandId(self.next_command_id);
        self.next_command_id = self.next_command_id.saturating_add(1);

        match &kind {
            PendingTrackActionKind::LaunchClip {
                scene_id,
                clip_id,
                legato_phase_tick,
                ..
            } => {
                let coord = SlotCoord::new(track_id, *scene_id);
                if let Some(slot) = self.slots.get_mut(&coord) {
                    slot.state = SlotState::QueuedPlay {
                        fire_tick: window.fire_tick,
                        command_id: cmd_id,
                        legato_phase_tick: *legato_phase_tick,
                    };
                }
                self.push_event(
                    Some(track_id),
                    Some(*scene_id),
                    Some(*clip_id),
                    LauncherEventKind::ClipQueued,
                    format!(
                        "片段排队：触发 {} tick，发射 {} tick，Legato 相位 {}",
                        window.trigger_tick, window.fire_tick, legato_phase_tick
                    ),
                );
            }
            PendingTrackActionKind::StopTrack {
                source_scene_id, ..
            } => {
                if let Some(active_scene) = self
                    .tracks
                    .get(&track_id)
                    .and_then(|t| t.active_scene)
                    .or(*source_scene_id)
                {
                    let coord = SlotCoord::new(track_id, active_scene);
                    if let Some(slot) = self.slots.get_mut(&coord) {
                        if slot.state.is_playing() {
                            slot.state = SlotState::QueuedStop {
                                fire_tick: window.fire_tick,
                                command_id: cmd_id,
                            };
                        }
                    }
                }
            }
            PendingTrackActionKind::ReleaseGate { scene_id } => {
                let coord = SlotCoord::new(track_id, *scene_id);
                if let Some(slot) = self.slots.get_mut(&coord) {
                    if slot.state.is_playing() {
                        slot.state = SlotState::QueuedStop {
                            fire_tick: window.fire_tick,
                            command_id: cmd_id,
                        };
                    }
                }
            }
        }

        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.pending_command_id = Some(cmd_id);
        }

        self.pending_commands.insert(
            cmd_id,
            PendingTrackAction {
                command_id: cmd_id,
                track_id,
                requested_tick: window.trigger_tick,
                fire_tick: window.fire_tick,
                window,
                kind,
            },
        );
        Ok(cmd_id)
    }

    fn revert_slot_queued_state(&mut self, cmd: &PendingTrackAction) {
        match &cmd.kind {
            PendingTrackActionKind::LaunchClip { scene_id, .. } => {
                let coord = SlotCoord::new(cmd.track_id, *scene_id);
                let is_active =
                    self.tracks.get(&cmd.track_id).and_then(|t| t.active_scene) == Some(*scene_id);
                if let Some(slot) = self.slots.get_mut(&coord) {
                    if matches!(slot.state, SlotState::QueuedPlay { command_id, .. } if command_id == cmd.command_id)
                    {
                        slot.state = if is_active {
                            SlotState::Playing {
                                start_tick: self.transport.tick,
                                phase_offset_tick: 0,
                                loop_count: 0,
                                chain_depth: 0,
                                next_follow_tick: None,
                            }
                        } else if slot.clip.is_some() {
                            SlotState::Stopped
                        } else if slot.stop_button_enabled {
                            SlotState::Empty
                        } else {
                            SlotState::StopDisabled
                        };
                    }
                }
            }
            PendingTrackActionKind::StopTrack {
                source_scene_id, ..
            } => {
                if let Some(scene_id) = self
                    .tracks
                    .get(&cmd.track_id)
                    .and_then(|t| t.active_scene)
                    .or(*source_scene_id)
                {
                    let coord = SlotCoord::new(cmd.track_id, scene_id);
                    if let Some(slot) = self.slots.get_mut(&coord) {
                        if matches!(slot.state, SlotState::QueuedStop { command_id, .. } if command_id == cmd.command_id)
                        {
                            slot.state = SlotState::Playing {
                                start_tick: self.transport.tick,
                                phase_offset_tick: 0,
                                loop_count: 0,
                                chain_depth: 0,
                                next_follow_tick: None,
                            };
                        }
                    }
                }
            }
            PendingTrackActionKind::ReleaseGate { scene_id } => {
                let coord = SlotCoord::new(cmd.track_id, *scene_id);
                if let Some(slot) = self.slots.get_mut(&coord) {
                    if matches!(slot.state, SlotState::QueuedStop { command_id, .. } if command_id == cmd.command_id)
                    {
                        slot.state = SlotState::Playing {
                            start_tick: self.transport.tick,
                            phase_offset_tick: 0,
                            loop_count: 0,
                            chain_depth: 0,
                            next_follow_tick: None,
                        };
                    }
                }
            }
        }
    }

    fn process_pending_up_to(&mut self, tick: u64) -> Result<(), LauncherError> {
        let mut due_ids: Vec<(u64, CommandId)> = self
            .pending_commands
            .iter()
            .filter(|(_, cmd)| cmd.fire_tick <= tick)
            .map(|(id, cmd)| (cmd.fire_tick, *id))
            .collect();
        due_ids.sort();

        for (_, cmd_id) in due_ids {
            let Some(cmd) = self.pending_commands.remove(&cmd_id) else {
                continue;
            };
            if let Some(track) = self.tracks.get_mut(&cmd.track_id) {
                if track.pending_command_id == Some(cmd_id) {
                    track.pending_command_id = None;
                }
            }
            match cmd.kind {
                PendingTrackActionKind::LaunchClip {
                    scene_id,
                    clip_id,
                    legato_phase_tick,
                    velocity,
                    from_follow,
                    chain_depth,
                } => {
                    self.execute_launch_clip(
                        cmd.track_id,
                        scene_id,
                        clip_id,
                        cmd.fire_tick,
                        legato_phase_tick,
                        velocity,
                        from_follow,
                        chain_depth,
                    )?;
                }
                PendingTrackActionKind::StopTrack {
                    source_scene_id,
                    from_scene_launch,
                } => {
                    self.finish_stop_track_immediate(
                        cmd.track_id,
                        source_scene_id,
                        from_scene_launch,
                    );
                }
                PendingTrackActionKind::ReleaseGate { scene_id } => {
                    let is_active = self.tracks.get(&cmd.track_id).and_then(|t| t.active_scene)
                        == Some(scene_id);
                    if is_active {
                        self.finish_stop_track_immediate(cmd.track_id, Some(scene_id), false);
                        self.push_event(
                            Some(cmd.track_id),
                            Some(scene_id),
                            None,
                            LauncherEventKind::ClipGatedOff,
                            "Gate 松开并停止片段".to_string(),
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_launch_clip(
        &mut self,
        track_id: TrackId,
        scene_id: SceneId,
        clip_id: ClipId,
        fire_tick: u64,
        legato_phase_tick: u64,
        velocity: f64,
        from_follow: bool,
        chain_depth: u16,
    ) -> Result<(), LauncherError> {
        let prev_scene = self.tracks.get(&track_id).and_then(|t| t.active_scene);
        if let Some(old_scene) = prev_scene {
            if old_scene != scene_id {
                let old_coord = SlotCoord::new(track_id, old_scene);
                if let Some(old_slot) = self.slots.get_mut(&old_coord) {
                    if old_slot.clip.is_some() {
                        old_slot.state = SlotState::Stopped;
                    } else if old_slot.stop_button_enabled {
                        old_slot.state = SlotState::Empty;
                    } else {
                        old_slot.state = SlotState::StopDisabled;
                    }
                }
            }
        }

        let coord = SlotCoord::new(track_id, scene_id);
        let (follow_spec, clip_len, legato_enabled) = {
            let Some(slot) = self.slots.get(&coord) else {
                return Err(LauncherError::ClipNotFound {
                    track_id: track_id.0,
                    scene_id: scene_id.0,
                });
            };
            let Some(clip) = slot.clip.as_ref() else {
                return Err(LauncherError::ClipNotFound {
                    track_id: track_id.0,
                    scene_id: scene_id.0,
                });
            };
            (
                clip.follow_action,
                clip.loop_region.len_ticks(),
                clip.launch_spec.legato_enabled,
            )
        };

        let effective_phase = if legato_enabled {
            if legato_phase_tick > 0 {
                self.total_legato_syncs = self.total_legato_syncs.saturating_add(1);
                self.push_event(
                    Some(track_id),
                    Some(scene_id),
                    Some(clip_id),
                    LauncherEventKind::LegatoPhaseSynced,
                    format!("Legato 相位对齐至 {} tick", legato_phase_tick),
                );
            }
            legato_phase_tick
        } else {
            0
        };

        let next_follow_tick = if follow_spec.enabled && follow_spec.total_weight() > 0 {
            let duration = follow_spec
                .timing
                .to_ticks(clip_len, self.transport.time_sig);
            let remaining = if legato_enabled && follow_spec.linked_to_clip_length {
                duration.saturating_sub(effective_phase % duration).max(1)
            } else {
                duration
            };
            Some(fire_tick.saturating_add(remaining))
        } else {
            None
        };

        let was_same_playing = prev_scene == Some(scene_id);
        if let Some(slot) = self.slots.get_mut(&coord) {
            slot.state = SlotState::Playing {
                start_tick: fire_tick,
                phase_offset_tick: effective_phase,
                loop_count: 0,
                chain_depth,
                next_follow_tick,
            };
            slot.last_played_tick = Some(fire_tick);
            slot.trigger_count = slot.trigger_count.saturating_add(1);
            slot.last_velocity = velocity;
        }
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.active_scene = Some(scene_id);
            track.last_phase_offset_tick = effective_phase;
        }

        self.total_triggers = self.total_triggers.saturating_add(1);
        if chain_depth > self.max_chain_depth_observed {
            self.max_chain_depth_observed = chain_depth;
        }

        let event_kind = if was_same_playing {
            LauncherEventKind::ClipRetriggered
        } else {
            LauncherEventKind::ClipLaunched
        };
        self.push_event(
            Some(track_id),
            Some(scene_id),
            Some(clip_id),
            event_kind,
            format!(
                "片段发射：{} tick，相位 {}，深度 {}，Follow来源={}",
                fire_tick, effective_phase, chain_depth, from_follow
            ),
        );

        if let Some(nft) = next_follow_tick {
            self.push_event(
                Some(track_id),
                Some(scene_id),
                Some(clip_id),
                LauncherEventKind::FollowActionScheduled,
                format!("已安排 Follow Action 于 {} tick 评估", nft),
            );
        }

        Ok(())
    }

    fn finish_stop_track_immediate(
        &mut self,
        track_id: TrackId,
        source_scene_id: Option<SceneId>,
        from_scene_launch: bool,
    ) {
        let prev_scene = self
            .tracks
            .get_mut(&track_id)
            .and_then(|t| t.active_scene.take());
        if let Some(scene_id) = prev_scene {
            let coord = SlotCoord::new(track_id, scene_id);
            if let Some(slot) = self.slots.get_mut(&coord) {
                slot.state = if slot.clip.is_some() {
                    SlotState::Stopped
                } else if slot.stop_button_enabled {
                    SlotState::Empty
                } else {
                    SlotState::StopDisabled
                };
            }
            self.push_event(
                Some(track_id),
                Some(scene_id),
                None,
                LauncherEventKind::ClipStopped,
                "片段已停止".to_string(),
            );
        }
        self.total_stops = self.total_stops.saturating_add(1);
        self.push_event(
            Some(track_id),
            source_scene_id.or(prev_scene),
            None,
            LauncherEventKind::TrackStopped,
            format!("轨道已停止（场景触发={}）", from_scene_launch),
        );
    }

    fn next_due_follow_tick(&self, target_tick: u64) -> Option<u64> {
        let mut min_tick: Option<u64> = None;
        for track in self.tracks.values() {
            let Some(scene_id) = track.active_scene else {
                continue;
            };
            let coord = SlotCoord::new(track.id, scene_id);
            let Some(slot) = self.slots.get(&coord) else {
                continue;
            };
            if let SlotState::Playing {
                next_follow_tick: Some(nft),
                ..
            } = slot.state
            {
                if nft <= target_tick {
                    min_tick = Some(match min_tick {
                        Some(cur) => cur.min(nft),
                        None => nft,
                    });
                }
            }
        }
        min_tick
    }

    fn process_due_follow_actions(
        &mut self,
        tick: u64,
    ) -> Result<Vec<FollowActionDecision>, LauncherError> {
        let mut due_sources = Vec::new();
        for track_id in &self.track_order {
            let Some(scene_id) = self.tracks.get(track_id).and_then(|t| t.active_scene) else {
                continue;
            };
            let coord = SlotCoord::new(*track_id, scene_id);
            if let Some(slot) = self.slots.get(&coord) {
                if let SlotState::Playing {
                    next_follow_tick: Some(nft),
                    chain_depth,
                    ..
                } = slot.state
                {
                    if nft <= tick {
                        due_sources.push((coord, chain_depth));
                    }
                }
            }
        }

        let mut decisions = Vec::new();
        for (source, current_depth) in due_sources {
            let Some(clip) = self.slots.get(&source).and_then(|s| s.clip.clone()) else {
                continue;
            };
            let scene_follow_allowed = self
                .scenes
                .get(&source.scene_id)
                .map(|s| s.follow_enabled)
                .unwrap_or(true);
            let spec = clip.follow_action;
            if !spec.enabled || !scene_follow_allowed {
                self.clear_slot_next_follow(source);
                self.push_event(
                    Some(source.track_id),
                    Some(source.scene_id),
                    Some(clip.id),
                    LauncherEventKind::FollowActionSkipped,
                    "Follow Action 已禁用".to_string(),
                );
                continue;
            }

            if current_depth >= spec.max_chain_depth {
                self.finish_stop_track_immediate(source.track_id, Some(source.scene_id), false);
                decisions.push(FollowActionDecision {
                    source,
                    selected_action: FollowActionKind::Stop,
                    branch: FollowBranch::FallbackStop,
                    roll_value: 0,
                    total_weight: spec.total_weight(),
                    target: None,
                    fire_tick: tick,
                    chain_depth: current_depth,
                    reason: "超过 Follow Action 最大链深度，执行安全停止".to_string(),
                });
                self.push_event(
                    Some(source.track_id),
                    Some(source.scene_id),
                    Some(clip.id),
                    LauncherEventKind::FollowActionSkipped,
                    format!("达到最大链深度 {}，停止播放", spec.max_chain_depth),
                );
                continue;
            }

            let total_weight = spec.total_weight();
            if total_weight == 0 {
                self.clear_slot_next_follow(source);
                decisions.push(FollowActionDecision {
                    source,
                    selected_action: FollowActionKind::None,
                    branch: FollowBranch::Disabled,
                    roll_value: 0,
                    total_weight: 0,
                    target: None,
                    fire_tick: tick,
                    chain_depth: current_depth,
                    reason: "总权重为 0，保持当前状态".to_string(),
                });
                continue;
            }

            let roll = self.rng.next_bounded_u32(total_weight);
            let (selected_action, branch) = if roll < spec.chance_a.weight {
                (spec.chance_a.action, FollowBranch::PrimaryA)
            } else {
                (spec.chance_b.action, FollowBranch::SecondaryB)
            };

            self.total_follow_evaluations = self.total_follow_evaluations.saturating_add(1);
            let target = self.resolve_follow_target(source, selected_action);
            let next_depth = current_depth.saturating_add(1);

            match (selected_action, target) {
                (FollowActionKind::None, _) => {
                    self.clear_slot_next_follow(source);
                    let decision = FollowActionDecision {
                        source,
                        selected_action,
                        branch,
                        roll_value: roll,
                        total_weight,
                        target: None,
                        fire_tick: tick,
                        chain_depth: current_depth,
                        reason: "命中无动作分支".to_string(),
                    };
                    self.push_event(
                        Some(source.track_id),
                        Some(source.scene_id),
                        Some(clip.id),
                        LauncherEventKind::FollowActionEvaluated,
                        decision.reason.clone(),
                    );
                    decisions.push(decision);
                }
                (FollowActionKind::Stop, _) => {
                    self.finish_stop_track_immediate(source.track_id, Some(source.scene_id), false);
                    self.total_follow_executions = self.total_follow_executions.saturating_add(1);
                    let decision = FollowActionDecision {
                        source,
                        selected_action,
                        branch,
                        roll_value: roll,
                        total_weight,
                        target: None,
                        fire_tick: tick,
                        chain_depth: next_depth,
                        reason: "命中停止动作".to_string(),
                    };
                    self.push_event(
                        Some(source.track_id),
                        Some(source.scene_id),
                        Some(clip.id),
                        LauncherEventKind::FollowActionEvaluated,
                        decision.reason.clone(),
                    );
                    decisions.push(decision);
                }
                (_, Some(target_coord)) => {
                    let target_clip = self.slots.get(&target_coord).and_then(|s| s.clip.clone());
                    if let Some(tc) = target_clip {
                        let legato_phase_tick =
                            self.compute_legato_phase(target_coord.track_id, &tc)?;
                        let fire_tick = if spec.respect_quantize {
                            let grid = self.resolve_clip_quantize(
                                target_coord.track_id,
                                target_coord.scene_id,
                                tc.launch_spec,
                            );
                            compute_quantize_window(
                                tick,
                                grid,
                                self.transport.time_sig,
                                self.lookahead_ticks,
                                self.early_latch_ticks,
                            )?
                            .fire_tick
                        } else {
                            tick
                        };

                        if fire_tick == tick {
                            self.execute_launch_clip(
                                target_coord.track_id,
                                target_coord.scene_id,
                                tc.id,
                                tick,
                                legato_phase_tick,
                                MAX_VELOCITY,
                                true,
                                next_depth,
                            )?;
                        } else {
                            let win = QuantizeWindow {
                                trigger_tick: tick,
                                fire_tick,
                                grid_ticks: fire_tick.saturating_sub(tick),
                                lookahead_ticks: self.lookahead_ticks,
                                early_latch_ticks: self.early_latch_ticks,
                                wait_ticks: fire_tick.saturating_sub(tick),
                                exact_boundary: false,
                                latched_current_boundary: false,
                            };
                            self.enqueue_track_command(
                                target_coord.track_id,
                                win,
                                PendingTrackActionKind::LaunchClip {
                                    scene_id: target_coord.scene_id,
                                    clip_id: tc.id,
                                    legato_phase_tick,
                                    velocity: MAX_VELOCITY,
                                    from_follow: true,
                                    chain_depth: next_depth,
                                },
                            )?;
                        }
                        self.total_follow_executions =
                            self.total_follow_executions.saturating_add(1);
                        let decision = FollowActionDecision {
                            source,
                            selected_action,
                            branch,
                            roll_value: roll,
                            total_weight,
                            target: Some(target_coord),
                            fire_tick,
                            chain_depth: next_depth,
                            reason: format!(
                                "命中 {:?}，跳转至场景 {}",
                                branch, target_coord.scene_id.0
                            ),
                        };
                        self.push_event(
                            Some(source.track_id),
                            Some(source.scene_id),
                            Some(clip.id),
                            LauncherEventKind::FollowActionEvaluated,
                            decision.reason.clone(),
                        );
                        decisions.push(decision);
                    }
                }
                (_, None) => {
                    if spec.stop_on_missing_target {
                        self.finish_stop_track_immediate(
                            source.track_id,
                            Some(source.scene_id),
                            false,
                        );
                    } else {
                        self.clear_slot_next_follow(source);
                    }
                    let decision = FollowActionDecision {
                        source,
                        selected_action,
                        branch: FollowBranch::FallbackStop,
                        roll_value: roll,
                        total_weight,
                        target: None,
                        fire_tick: tick,
                        chain_depth: next_depth,
                        reason: "目标片段缺失，执行回退策略".to_string(),
                    };
                    self.push_event(
                        Some(source.track_id),
                        Some(source.scene_id),
                        Some(clip.id),
                        LauncherEventKind::FollowActionSkipped,
                        decision.reason.clone(),
                    );
                    decisions.push(decision);
                }
            }
        }
        Ok(decisions)
    }

    fn clear_slot_next_follow(&mut self, coord: SlotCoord) {
        if let Some(slot) = self.slots.get_mut(&coord) {
            if let SlotState::Playing {
                next_follow_tick, ..
            } = &mut slot.state
            {
                *next_follow_tick = None;
            }
        }
    }

    fn update_loop_counts(&mut self, current_tick: u64) {
        for track_id in &self.track_order {
            let Some(scene_id) = self.tracks.get(track_id).and_then(|t| t.active_scene) else {
                continue;
            };
            let coord = SlotCoord::new(*track_id, scene_id);
            if let Some(slot) = self.slots.get_mut(&coord) {
                let len = slot
                    .clip
                    .as_ref()
                    .map(|c| c.loop_region.len_ticks())
                    .unwrap_or(1)
                    .max(1);
                if let SlotState::Playing {
                    start_tick,
                    phase_offset_tick,
                    loop_count,
                    ..
                } = &mut slot.state
                {
                    let elapsed = current_tick.saturating_sub(*start_tick);
                    *loop_count = phase_offset_tick.saturating_add(elapsed) / len;
                }
            }
        }
    }

    fn occupied_scenes_on_track(&self, track_id: TrackId) -> Vec<SceneId> {
        let mut out = Vec::new();
        for scene_id in &self.scene_order {
            let coord = SlotCoord::new(track_id, *scene_id);
            if let Some(slot) = self.slots.get(&coord) {
                if slot.clip.is_some() {
                    out.push(*scene_id);
                }
            }
        }
        out
    }

    fn push_event(
        &mut self,
        track_id: Option<TrackId>,
        scene_id: Option<SceneId>,
        clip_id: Option<ClipId>,
        kind: LauncherEventKind,
        detail: String,
    ) {
        let event = LauncherEvent {
            seq: self.next_event_seq,
            tick: self.transport.tick,
            track_id,
            scene_id,
            clip_id,
            kind,
            detail,
        };
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        if self.event_log.len() >= MAX_HISTORY_EVENTS {
            self.event_log.remove(0);
        }
        self.event_log.push(event);
    }
}

fn validate_tempo(bpm: f64) -> Result<(), LauncherError> {
    if !bpm.is_finite() || bpm < MIN_BPM || bpm > MAX_BPM {
        return Err(LauncherError::InvalidTempo {
            bpm: format!("{:.2}", bpm),
        });
    }
    Ok(())
}

fn validate_velocity(velocity: f64) -> Result<(), LauncherError> {
    if !velocity.is_finite() || velocity < MIN_VELOCITY || velocity > MAX_VELOCITY {
        return Err(LauncherError::InvalidVelocity {
            velocity: format!("{:.3}", velocity),
        });
    }
    Ok(())
}

fn validate_name(name: &str) -> Result<(), LauncherError> {
    let char_count = name.chars().count();
    if char_count == 0 || char_count > MAX_NAME_LEN {
        return Err(LauncherError::InvalidNameLength {
            len: char_count,
            max: MAX_NAME_LEN,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
