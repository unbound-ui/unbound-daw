use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const CANONICAL_PPQ: u32 = 960;
const FULL_BPS: u32 = 10_000;
const MAX_BEATS_PER_BAR: u8 = 32;
const MAX_BEAT_UNIT: u8 = 32;
const DEFAULT_MAX_CHAIN_DEPTH: u32 = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FollowActionError {
    EmptyName(&'static str),
    InvalidTimeSignature {
        beats_per_bar: u8,
        beat_unit: u8,
    },
    InvalidPpq(u32),
    InvalidDuration(&'static str),
    InvalidChance {
        chance_bps: u16,
    },
    ZeroTotalWeight,
    DuplicateSceneId(u32),
    DuplicateClipId {
        track_id: u32,
        clip_id: u32,
    },
    SceneNotFound(u32),
    ClipNotFound {
        track_id: u32,
        clip_id: u32,
    },
    TargetOutOfRange {
        target: u32,
        limit: usize,
    },
    ChainDepthExceeded {
        max_depth: u32,
    },
    SelfLoopForbidden {
        scene_id: u32,
    },
    EmptySceneDeck,
    ClockRegression {
        previous_tick: u64,
        current_tick: u64,
    },
    InvalidRollBound,
    ArithmeticOverflow(&'static str),
}

impl fmt::Display for FollowActionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName(field) => write!(f, "字段「{field}」不能为空"),
            Self::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
            } => write!(
                f,
                "无效拍号 {beats_per_bar}/{beat_unit}：每小节拍数须在 1..=32 且拍号分母须为 1/2/4/8/16/32"
            ),
            Self::InvalidPpq(ppq) => {
                write!(f, "无效 PPQ 值 {ppq}：须大于 0 且能被 4 整除")
            }
            Self::InvalidDuration(reason) => write!(f, "无效时值设置：{reason}"),
            Self::InvalidChance { chance_bps } => {
                write!(f, "无效触发概率 {chance_bps} bps：须在 0..=10000 之间")
            }
            Self::ZeroTotalWeight => write!(f, "已启用的跟随动作总权重不能为 0"),
            Self::DuplicateSceneId(id) => write!(f, "场景编号 {id} 已存在，不能重复注册"),
            Self::DuplicateClipId { track_id, clip_id } => {
                write!(f, "轨道 {track_id} 中的片段编号 {clip_id} 已存在")
            }
            Self::SceneNotFound(id) => write!(f, "未找到场景编号 {id}"),
            Self::ClipNotFound { track_id, clip_id } => {
                write!(f, "未找到轨道 {track_id} 中的片段编号 {clip_id}")
            }
            Self::TargetOutOfRange { target, limit } => {
                write!(f, "跳转目标索引 {target} 超出有效范围（总数 {limit}）")
            }
            Self::ChainDepthExceeded { max_depth } => {
                write!(f, "跟随动作链式触发深度超过上限 {max_depth}")
            }
            Self::SelfLoopForbidden { scene_id } => {
                write!(f, "场景 {scene_id} 禁止在当前策略下形成自环跳转")
            }
            Self::EmptySceneDeck => write!(f, "场景列表为空，无法执行跳转解析"),
            Self::ClockRegression {
                previous_tick,
                current_tick,
            } => write!(
                f,
                "时钟 tick 不能倒退：当前 {current_tick} 小于先前 {previous_tick}"
            ),
            Self::InvalidRollBound => write!(f, "随机数上界必须大于 0"),
            Self::ArithmeticOverflow(label) => write!(f, "数值计算溢出：{label}"),
        }
    }
}

impl std::error::Error for FollowActionError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    beats_per_bar: u8,
    beat_unit: u8,
}

impl TimeSignature {
    pub fn new(beats_per_bar: u8, beat_unit: u8) -> Result<Self, FollowActionError> {
        let valid_beats = (1..=MAX_BEATS_PER_BAR).contains(&beats_per_bar);
        let valid_unit = (1..=MAX_BEAT_UNIT).contains(&beat_unit) && beat_unit.is_power_of_two();
        if !valid_beats || !valid_unit {
            return Err(FollowActionError::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
            });
        }
        Ok(Self {
            beats_per_bar,
            beat_unit,
        })
    }

    pub fn common_time() -> Self {
        Self {
            beats_per_bar: 4,
            beat_unit: 4,
        }
    }

    pub fn beats_per_bar(&self) -> u8 {
        self.beats_per_bar
    }

    pub fn beat_unit(&self) -> u8 {
        self.beat_unit
    }

    pub fn ticks_per_beat(&self, ppq: u32) -> Result<u64, FollowActionError> {
        if ppq == 0 || !ppq.is_multiple_of(4) {
            return Err(FollowActionError::InvalidPpq(ppq));
        }
        let whole_note_ticks = (ppq as u64)
            .checked_mul(4)
            .ok_or(FollowActionError::ArithmeticOverflow("全音符 tick"))?;
        let unit = self.beat_unit as u64;
        if !whole_note_ticks.is_multiple_of(unit) {
            return Err(FollowActionError::InvalidPpq(ppq));
        }
        Ok(whole_note_ticks / unit)
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> Result<u64, FollowActionError> {
        let beat_ticks = self.ticks_per_beat(ppq)?;
        beat_ticks
            .checked_mul(self.beats_per_bar as u64)
            .ok_or(FollowActionError::ArithmeticOverflow("每小节 tick"))
    }

    pub fn ticks_per_sixteenth(&self, ppq: u32) -> Result<u64, FollowActionError> {
        if ppq == 0 || !ppq.is_multiple_of(4) {
            return Err(FollowActionError::InvalidPpq(ppq));
        }
        Ok((ppq / 4) as u64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct FollowActionDelay {
    pub bars: u32,
    pub beats: u32,
    pub sixteenths: u32,
}

impl FollowActionDelay {
    pub fn new(bars: u32, beats: u32, sixteenths: u32) -> Self {
        Self {
            bars,
            beats,
            sixteenths,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.bars == 0 && self.beats == 0 && self.sixteenths == 0
    }

    pub fn to_ticks(&self, sig: TimeSignature, ppq: u32) -> Result<u64, FollowActionError> {
        let bar_ticks = sig.ticks_per_bar(ppq)?;
        let beat_ticks = sig.ticks_per_beat(ppq)?;
        let sixteenth_ticks = sig.ticks_per_sixteenth(ppq)?;

        let bars_part = (self.bars as u64)
            .checked_mul(bar_ticks)
            .ok_or(FollowActionError::ArithmeticOverflow("小节偏移 tick"))?;
        let beats_part = (self.beats as u64)
            .checked_mul(beat_ticks)
            .ok_or(FollowActionError::ArithmeticOverflow("拍偏移 tick"))?;
        let sixteenths_part = (self.sixteenths as u64)
            .checked_mul(sixteenth_ticks)
            .ok_or(FollowActionError::ArithmeticOverflow("十六分音符偏移 tick"))?;

        bars_part
            .checked_add(beats_part)
            .and_then(|v| v.checked_add(sixteenths_part))
            .ok_or(FollowActionError::ArithmeticOverflow("总延迟 tick"))
    }

    pub fn from_ticks(
        total_ticks: u64,
        sig: TimeSignature,
        ppq: u32,
    ) -> Result<Self, FollowActionError> {
        let bar_ticks = sig.ticks_per_bar(ppq)?;
        let beat_ticks = sig.ticks_per_beat(ppq)?;
        let sixteenth_ticks = sig.ticks_per_sixteenth(ppq)?;

        let bars_u64 = total_ticks / bar_ticks;
        let rem_after_bars = total_ticks % bar_ticks;
        let beats_u64 = rem_after_bars / beat_ticks;
        let rem_after_beats = rem_after_bars % beat_ticks;
        let sixteenths_u64 = rem_after_beats / sixteenth_ticks;

        let bars = u32::try_from(bars_u64)
            .map_err(|_| FollowActionError::ArithmeticOverflow("小节数超出 u32"))?;
        let beats = u32::try_from(beats_u64)
            .map_err(|_| FollowActionError::ArithmeticOverflow("拍数超出 u32"))?;
        let sixteenths = u32::try_from(sixteenths_u64)
            .map_err(|_| FollowActionError::ArithmeticOverflow("十六分音符数超出 u32"))?;

        Ok(Self {
            bars,
            beats,
            sixteenths,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkedClipMode {
    Unlinked,
    LinkedToClipLength { cycles: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlobalQuantization {
    None,
    EightBars,
    FourBars,
    TwoBars,
    OneBar,
    HalfNote,
    QuarterNote,
    EighthNote,
    SixteenthNote,
}

impl GlobalQuantization {
    pub fn grid_ticks(
        &self,
        sig: TimeSignature,
        ppq: u32,
    ) -> Result<Option<u64>, FollowActionError> {
        let bar = sig.ticks_per_bar(ppq)?;
        if ppq == 0 || !ppq.is_multiple_of(4) {
            return Err(FollowActionError::InvalidPpq(ppq));
        }
        let q = ppq as u64;
        let ticks = match self {
            Self::None => return Ok(None),
            Self::EightBars => bar
                .checked_mul(8)
                .ok_or(FollowActionError::ArithmeticOverflow("八小节量化网格"))?,
            Self::FourBars => bar
                .checked_mul(4)
                .ok_or(FollowActionError::ArithmeticOverflow("四小节量化网格"))?,
            Self::TwoBars => bar
                .checked_mul(2)
                .ok_or(FollowActionError::ArithmeticOverflow("二小节量化网格"))?,
            Self::OneBar => bar,
            Self::HalfNote => q
                .checked_mul(2)
                .ok_or(FollowActionError::ArithmeticOverflow("二分音符量化网格"))?,
            Self::QuarterNote => q,
            Self::EighthNote => q / 2,
            Self::SixteenthNote => q / 4,
        };
        Ok(Some(ticks))
    }

    pub fn next_quantized_tick(
        &self,
        tick: u64,
        sig: TimeSignature,
        ppq: u32,
    ) -> Result<u64, FollowActionError> {
        let Some(grid) = self.grid_ticks(sig, ppq)? else {
            return Ok(tick);
        };
        let rem = tick % grid;
        if rem == 0 {
            return Ok(tick);
        }
        tick.checked_add(grid - rem)
            .ok_or(FollowActionError::ArithmeticOverflow("量化目标 tick"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CountdownPhase {
    Idle,
    Counting,
    QuantizeWaiting,
    Fired,
    Cancelled,
}

impl CountdownPhase {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Counting => "倒计时中",
            Self::QuantizeWaiting => "等待量化点",
            Self::Fired => "已触发",
            Self::Cancelled => "已取消",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CountdownState {
    pub phase: CountdownPhase,
    pub armed_at_tick: u64,
    pub delay_fire_tick: u64,
    pub quantized_fire_tick: u64,
    pub remaining_ticks: u64,
    pub remaining_delay: FollowActionDelay,
    pub progress_bps: u16,
}

impl CountdownState {
    pub fn idle() -> Self {
        Self {
            phase: CountdownPhase::Idle,
            armed_at_tick: 0,
            delay_fire_tick: 0,
            quantized_fire_tick: 0,
            remaining_ticks: 0,
            remaining_delay: FollowActionDelay::new(0, 0, 0),
            progress_bps: 0,
        }
    }

    pub fn arm(
        armed_at_tick: u64,
        delay_ticks: u64,
        quantization: GlobalQuantization,
        sig: TimeSignature,
        ppq: u32,
    ) -> Result<Self, FollowActionError> {
        let delay_fire_tick = armed_at_tick
            .checked_add(delay_ticks)
            .ok_or(FollowActionError::ArithmeticOverflow("延迟触发 tick"))?;
        let quantized_fire_tick = quantization.next_quantized_tick(delay_fire_tick, sig, ppq)?;
        let remaining_ticks = quantized_fire_tick.saturating_sub(armed_at_tick);
        let remaining_delay = FollowActionDelay::from_ticks(remaining_ticks, sig, ppq)?;
        let phase = if remaining_ticks == 0 {
            CountdownPhase::Fired
        } else if delay_ticks == 0 && quantized_fire_tick > armed_at_tick {
            CountdownPhase::QuantizeWaiting
        } else {
            CountdownPhase::Counting
        };
        let progress_bps = if remaining_ticks == 0 { 10_000 } else { 0 };
        Ok(Self {
            phase,
            armed_at_tick,
            delay_fire_tick,
            quantized_fire_tick,
            remaining_ticks,
            remaining_delay,
            progress_bps,
        })
    }

    pub fn update(
        &mut self,
        current_tick: u64,
        sig: TimeSignature,
        ppq: u32,
    ) -> Result<bool, FollowActionError> {
        if matches!(
            self.phase,
            CountdownPhase::Idle | CountdownPhase::Fired | CountdownPhase::Cancelled
        ) {
            return Ok(false);
        }
        if current_tick < self.armed_at_tick {
            return Err(FollowActionError::ClockRegression {
                previous_tick: self.armed_at_tick,
                current_tick,
            });
        }
        if current_tick >= self.quantized_fire_tick {
            self.remaining_ticks = 0;
            self.remaining_delay = FollowActionDelay::new(0, 0, 0);
            self.progress_bps = 10_000;
            self.phase = CountdownPhase::Fired;
            return Ok(true);
        }
        self.remaining_ticks = self.quantized_fire_tick - current_tick;
        self.remaining_delay = FollowActionDelay::from_ticks(self.remaining_ticks, sig, ppq)?;
        let total_span = self.quantized_fire_tick.saturating_sub(self.armed_at_tick);
        if total_span == 0 {
            self.progress_bps = 10_000;
        } else {
            let elapsed = current_tick.saturating_sub(self.armed_at_tick);
            let bps = ((elapsed as u128) * (FULL_BPS as u128)) / (total_span as u128);
            self.progress_bps = bps.min(FULL_BPS as u128) as u16;
        }
        self.phase = if current_tick >= self.delay_fire_tick {
            CountdownPhase::QuantizeWaiting
        } else {
            CountdownPhase::Counting
        };
        Ok(false)
    }

    pub fn cancel(&mut self) {
        self.phase = CountdownPhase::Cancelled;
        self.remaining_ticks = 0;
        self.remaining_delay = FollowActionDelay::new(0, 0, 0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowActionKind {
    NoAction,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    Any,
    Other,
    JumpToIndex(u32),
}

impl FollowActionKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::NoAction => "无动作",
            Self::Stop => "停止",
            Self::PlayAgain => "重新播放",
            Self::Previous => "上一个",
            Self::Next => "下一个",
            Self::First => "第一个",
            Self::Last => "最后一个",
            Self::Any => "任意",
            Self::Other => "其他任意",
            Self::JumpToIndex(_) => "跳转指定索引",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FollowActionBranch {
    pub kind: FollowActionKind,
    pub weight: u32,
}

impl FollowActionBranch {
    pub fn new(kind: FollowActionKind, weight: u32) -> Self {
        Self { kind, weight }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowActionConfig {
    pub enabled: bool,
    pub delay: FollowActionDelay,
    pub linked: LinkedClipMode,
    pub slot_a: FollowActionBranch,
    pub slot_b: FollowActionBranch,
    pub extra_branches: Vec<FollowActionBranch>,
    pub global_chance_bps: u16,
    pub quantization: GlobalQuantization,
}

impl FollowActionConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            delay: FollowActionDelay::new(1, 0, 0),
            linked: LinkedClipMode::Unlinked,
            slot_a: FollowActionBranch::new(FollowActionKind::NoAction, 1),
            slot_b: FollowActionBranch::new(FollowActionKind::NoAction, 0),
            extra_branches: Vec::new(),
            global_chance_bps: 10_000,
            quantization: GlobalQuantization::None,
        }
    }

    pub fn new_ab(
        delay: FollowActionDelay,
        slot_a: FollowActionBranch,
        slot_b: FollowActionBranch,
    ) -> Self {
        Self {
            enabled: true,
            delay,
            linked: LinkedClipMode::Unlinked,
            slot_a,
            slot_b,
            extra_branches: Vec::new(),
            global_chance_bps: 10_000,
            quantization: GlobalQuantization::None,
        }
    }

    pub fn all_branches(&self) -> Vec<FollowActionBranch> {
        let mut list = Vec::with_capacity(2 + self.extra_branches.len());
        list.push(self.slot_a);
        list.push(self.slot_b);
        list.extend_from_slice(&self.extra_branches);
        list
    }

    pub fn total_weight(&self) -> Result<u64, FollowActionError> {
        let mut sum: u64 = 0;
        for branch in self.all_branches() {
            sum = sum
                .checked_add(branch.weight as u64)
                .ok_or(FollowActionError::ArithmeticOverflow("分支总权重"))?;
        }
        Ok(sum)
    }

    pub fn validate(&self, sig: TimeSignature, ppq: u32) -> Result<(), FollowActionError> {
        if self.global_chance_bps > FULL_BPS as u16 {
            return Err(FollowActionError::InvalidChance {
                chance_bps: self.global_chance_bps,
            });
        }
        let _ = sig.ticks_per_bar(ppq)?;
        let _ = self.quantization.grid_ticks(sig, ppq)?;
        match self.linked {
            LinkedClipMode::Unlinked => {
                let _ = self.delay.to_ticks(sig, ppq)?;
            }
            LinkedClipMode::LinkedToClipLength { cycles } => {
                if cycles == 0 {
                    return Err(FollowActionError::InvalidDuration(
                        "链接片段循环次数须大于 0",
                    ));
                }
            }
        }
        if self.enabled {
            let total = self.total_weight()?;
            if total == 0 {
                return Err(FollowActionError::ZeroTotalWeight);
            }
        }
        Ok(())
    }

    pub fn normalized_distribution(&self) -> Result<ProbabilityDistribution, FollowActionError> {
        if self.global_chance_bps > FULL_BPS as u16 {
            return Err(FollowActionError::InvalidChance {
                chance_bps: self.global_chance_bps,
            });
        }
        let branches = self.all_branches();
        let total = self.total_weight()?;
        if total == 0 {
            return Err(FollowActionError::ZeroTotalWeight);
        }
        let mut items = Vec::with_capacity(branches.len());
        let mut remainders: Vec<(usize, u128)> = Vec::with_capacity(branches.len());
        let mut allocated: u32 = 0;

        for (idx, branch) in branches.iter().enumerate() {
            let num = (branch.weight as u128) * (FULL_BPS as u128);
            let denom = total as u128;
            let base = (num / denom) as u32;
            let rem = num % denom;
            allocated += base;
            items.push(NormalizedBranchShare {
                branch_index: idx,
                kind: branch.kind,
                weight: branch.weight,
                share_bps: base,
            });
            remainders.push((idx, rem));
        }

        let mut leftover = FULL_BPS.saturating_sub(allocated);
        remainders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (idx, _) in remainders {
            if leftover == 0 {
                break;
            }
            if items[idx].weight > 0 {
                items[idx].share_bps += 1;
                leftover -= 1;
            }
        }

        Ok(ProbabilityDistribution {
            total_weight: total,
            global_chance_bps: self.global_chance_bps,
            branches: items,
        })
    }

    pub fn effective_delay_ticks(
        &self,
        clip_length_ticks: Option<u64>,
        sig: TimeSignature,
        ppq: u32,
    ) -> Result<u64, FollowActionError> {
        match self.linked {
            LinkedClipMode::Unlinked => self.delay.to_ticks(sig, ppq),
            LinkedClipMode::LinkedToClipLength { cycles } => {
                if cycles == 0 {
                    return Err(FollowActionError::InvalidDuration(
                        "链接片段循环次数须大于 0",
                    ));
                }
                let base = clip_length_ticks
                    .ok_or(FollowActionError::InvalidDuration("链接模式下缺少片段长度"))?;
                if base == 0 {
                    return Err(FollowActionError::InvalidDuration("链接片段长度须大于 0"));
                }
                base.checked_mul(cycles as u64)
                    .ok_or(FollowActionError::ArithmeticOverflow("链接循环总时长"))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NormalizedBranchShare {
    pub branch_index: usize,
    pub kind: FollowActionKind,
    pub weight: u32,
    pub share_bps: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbabilityDistribution {
    pub total_weight: u64,
    pub global_chance_bps: u16,
    pub branches: Vec<NormalizedBranchShare>,
}

impl ProbabilityDistribution {
    pub fn total_bps(&self) -> u32 {
        self.branches.iter().map(|b| b.share_bps).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn state(&self) -> u64 {
        self.state
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn next_bound(&mut self, bound: u64) -> Result<u64, FollowActionError> {
        if bound == 0 {
            return Err(FollowActionError::InvalidRollBound);
        }
        Ok(self.next_u64() % bound)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SelectionAudit {
    pub chosen_branch_index: Option<usize>,
    pub chosen_kind: FollowActionKind,
    pub chance_roll_bps: u16,
    pub weight_roll: u64,
    pub total_weight: u64,
    pub skipped_by_chance: bool,
}

pub fn select_follow_action_branch(
    config: &FollowActionConfig,
    chance_roll_bps: u16,
    weight_roll: u64,
) -> Result<SelectionAudit, FollowActionError> {
    if config.global_chance_bps > FULL_BPS as u16 {
        return Err(FollowActionError::InvalidChance {
            chance_bps: config.global_chance_bps,
        });
    }
    if !config.enabled {
        return Ok(SelectionAudit {
            chosen_branch_index: None,
            chosen_kind: FollowActionKind::NoAction,
            chance_roll_bps,
            weight_roll,
            total_weight: 0,
            skipped_by_chance: false,
        });
    }
    let total = config.total_weight()?;
    if total == 0 {
        return Err(FollowActionError::ZeroTotalWeight);
    }
    let norm_chance_roll = chance_roll_bps % (FULL_BPS as u16);
    if config.global_chance_bps == 0 || norm_chance_roll >= config.global_chance_bps {
        return Ok(SelectionAudit {
            chosen_branch_index: None,
            chosen_kind: FollowActionKind::NoAction,
            chance_roll_bps: norm_chance_roll,
            weight_roll,
            total_weight: total,
            skipped_by_chance: true,
        });
    }
    let target = weight_roll % total;
    let branches = config.all_branches();
    let mut cursor: u64 = 0;
    for (idx, branch) in branches.iter().enumerate() {
        if branch.weight == 0 {
            continue;
        }
        let next_cursor = cursor.saturating_add(branch.weight as u64);
        if target < next_cursor {
            return Ok(SelectionAudit {
                chosen_branch_index: Some(idx),
                chosen_kind: branch.kind,
                chance_roll_bps: norm_chance_roll,
                weight_roll: target,
                total_weight: total,
                skipped_by_chance: false,
            });
        }
        cursor = next_cursor;
    }
    Err(FollowActionError::ZeroTotalWeight)
}

pub fn resolve_target_index(
    kind: FollowActionKind,
    current_index: usize,
    total_count: usize,
    tie_roll: u64,
) -> Result<Option<usize>, FollowActionError> {
    if total_count == 0 {
        return Err(FollowActionError::EmptySceneDeck);
    }
    let resolved = match kind {
        FollowActionKind::NoAction | FollowActionKind::Stop => None,
        FollowActionKind::PlayAgain => Some(current_index.min(total_count - 1)),
        FollowActionKind::Previous => {
            if current_index == 0 {
                Some(0)
            } else {
                Some(current_index - 1)
            }
        }
        FollowActionKind::Next => {
            if current_index + 1 >= total_count {
                Some(total_count - 1)
            } else {
                Some(current_index + 1)
            }
        }
        FollowActionKind::First => Some(0),
        FollowActionKind::Last => Some(total_count - 1),
        FollowActionKind::Any => Some((tie_roll % (total_count as u64)) as usize),
        FollowActionKind::Other => {
            if total_count == 1 {
                None
            } else {
                let offset = (tie_roll % ((total_count - 1) as u64)) as usize;
                let candidate = if offset >= current_index {
                    offset + 1
                } else {
                    offset
                };
                Some(candidate)
            }
        }
        FollowActionKind::JumpToIndex(target) => {
            let idx = target as usize;
            if idx >= total_count {
                return Err(FollowActionError::TargetOutOfRange {
                    target,
                    limit: total_count,
                });
            }
            Some(idx)
        }
    };
    Ok(resolved)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneEntry {
    pub scene_id: u32,
    pub name: String,
    pub config: FollowActionConfig,
    pub clip_count: u32,
    pub tags: BTreeSet<String>,
}

impl SceneEntry {
    pub fn new(
        scene_id: u32,
        name: &str,
        config: FollowActionConfig,
    ) -> Result<Self, FollowActionError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(FollowActionError::EmptyName("scene.name"));
        }
        Ok(Self {
            scene_id,
            name: trimmed.to_string(),
            config,
            clip_count: 0,
            tags: BTreeSet::new(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipSlotEntry {
    pub track_id: u32,
    pub clip_id: u32,
    pub name: String,
    pub length_ticks: u64,
    pub config: FollowActionConfig,
    pub muted: bool,
}

impl ClipSlotEntry {
    pub fn new(
        track_id: u32,
        clip_id: u32,
        name: &str,
        length_ticks: u64,
        config: FollowActionConfig,
    ) -> Result<Self, FollowActionError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(FollowActionError::EmptyName("clip.name"));
        }
        if length_ticks == 0 {
            return Err(FollowActionError::InvalidDuration("片段长度 tick 须大于 0"));
        }
        Ok(Self {
            track_id,
            clip_id,
            name: trimmed.to_string(),
            length_ticks,
            config,
            muted: false,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionEvent {
    pub tick: u64,
    pub from_scene_id: u32,
    pub to_scene_id: Option<u32>,
    pub audit: SelectionAudit,
    pub chain_step: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainSafetyReport {
    pub total_scenes: usize,
    pub self_loop_scenes: BTreeSet<u32>,
    pub dead_end_scenes: BTreeSet<u32>,
    pub out_of_range_scenes: BTreeMap<u32, u32>,
}

impl ChainSafetyReport {
    pub fn is_clean(&self) -> bool {
        self.self_loop_scenes.is_empty() && self.out_of_range_scenes.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainSimulationReport {
    pub steps_requested: u32,
    pub steps_executed: u32,
    pub stopped_early: bool,
    pub visit_counts: BTreeMap<u32, u64>,
    pub visit_share_bps: BTreeMap<u32, u32>,
    pub trace: Vec<TransitionEvent>,
}

pub struct FollowActionChainEngine {
    time_signature: TimeSignature,
    ppq: u32,
    scenes: BTreeMap<u32, SceneEntry>,
    clips: BTreeMap<u32, BTreeMap<u32, ClipSlotEntry>>,
    current_scene_id: Option<u32>,
    current_tick: u64,
    countdown: CountdownState,
    rng: DeterministicPrng,
    max_chain_depth: u32,
    history: Vec<TransitionEvent>,
    visit_counts: BTreeMap<u32, u64>,
}

impl FollowActionChainEngine {
    pub fn new(time_signature: TimeSignature, seed: u64) -> Self {
        Self {
            time_signature,
            ppq: CANONICAL_PPQ,
            scenes: BTreeMap::new(),
            clips: BTreeMap::new(),
            current_scene_id: None,
            current_tick: 0,
            countdown: CountdownState::idle(),
            rng: DeterministicPrng::new(seed),
            max_chain_depth: DEFAULT_MAX_CHAIN_DEPTH,
            history: Vec::new(),
            visit_counts: BTreeMap::new(),
        }
    }

    pub fn with_max_chain_depth(mut self, max_depth: u32) -> Result<Self, FollowActionError> {
        if max_depth == 0 {
            return Err(FollowActionError::InvalidDuration("链式最大深度须大于 0"));
        }
        self.max_chain_depth = max_depth;
        Ok(self)
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn time_signature(&self) -> TimeSignature {
        self.time_signature
    }

    pub fn current_scene_id(&self) -> Option<u32> {
        self.current_scene_id
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn countdown(&self) -> CountdownState {
        self.countdown
    }

    pub fn history(&self) -> &[TransitionEvent] {
        &self.history
    }

    pub fn visit_counts(&self) -> &BTreeMap<u32, u64> {
        &self.visit_counts
    }

    pub fn register_scene(&mut self, scene: SceneEntry) -> Result<(), FollowActionError> {
        if self.scenes.contains_key(&scene.scene_id) {
            return Err(FollowActionError::DuplicateSceneId(scene.scene_id));
        }
        scene.config.validate(self.time_signature, self.ppq)?;
        self.scenes.insert(scene.scene_id, scene);
        Ok(())
    }

    pub fn register_clip(&mut self, clip: ClipSlotEntry) -> Result<(), FollowActionError> {
        let track_map = self.clips.entry(clip.track_id).or_default();
        if track_map.contains_key(&clip.clip_id) {
            return Err(FollowActionError::DuplicateClipId {
                track_id: clip.track_id,
                clip_id: clip.clip_id,
            });
        }
        clip.config.validate(self.time_signature, self.ppq)?;
        let _ = clip.config.effective_delay_ticks(
            Some(clip.length_ticks),
            self.time_signature,
            self.ppq,
        )?;
        track_map.insert(clip.clip_id, clip);
        Ok(())
    }

    pub fn clip_countdown(
        &self,
        track_id: u32,
        clip_id: u32,
        armed_at_tick: u64,
    ) -> Result<CountdownState, FollowActionError> {
        let clip = self
            .clips
            .get(&track_id)
            .and_then(|m| m.get(&clip_id))
            .ok_or(FollowActionError::ClipNotFound { track_id, clip_id })?;
        let delay_ticks = clip.config.effective_delay_ticks(
            Some(clip.length_ticks),
            self.time_signature,
            self.ppq,
        )?;
        CountdownState::arm(
            armed_at_tick,
            delay_ticks,
            clip.config.quantization,
            self.time_signature,
            self.ppq,
        )
    }

    pub fn scene_order(&self) -> Vec<u32> {
        self.scenes.keys().copied().collect()
    }

    pub fn launch_scene(
        &mut self,
        scene_id: u32,
        at_tick: u64,
    ) -> Result<CountdownState, FollowActionError> {
        if at_tick < self.current_tick {
            return Err(FollowActionError::ClockRegression {
                previous_tick: self.current_tick,
                current_tick: at_tick,
            });
        }
        let scene = self
            .scenes
            .get(&scene_id)
            .ok_or(FollowActionError::SceneNotFound(scene_id))?;
        self.current_tick = at_tick;
        self.current_scene_id = Some(scene_id);
        *self.visit_counts.entry(scene_id).or_insert(0) += 1;

        if !scene.config.enabled {
            self.countdown = CountdownState::idle();
            return Ok(self.countdown);
        }

        let delay_ticks =
            scene
                .config
                .effective_delay_ticks(None, self.time_signature, self.ppq)?;
        let state = CountdownState::arm(
            at_tick,
            delay_ticks,
            scene.config.quantization,
            self.time_signature,
            self.ppq,
        )?;
        self.countdown = state;
        Ok(state)
    }

    pub fn cancel_pending(&mut self) -> CountdownState {
        self.countdown.cancel();
        self.countdown
    }

    pub fn advance_to_tick(
        &mut self,
        target_tick: u64,
    ) -> Result<Vec<TransitionEvent>, FollowActionError> {
        if target_tick < self.current_tick {
            return Err(FollowActionError::ClockRegression {
                previous_tick: self.current_tick,
                current_tick: target_tick,
            });
        }
        let mut emitted = Vec::new();
        let mut depth: u32 = 0;

        loop {
            let Some(active_id) = self.current_scene_id else {
                self.current_tick = target_tick;
                break;
            };
            if matches!(
                self.countdown.phase,
                CountdownPhase::Idle | CountdownPhase::Cancelled | CountdownPhase::Fired
            ) {
                self.current_tick = target_tick;
                break;
            }
            let fire_tick = self.countdown.quantized_fire_tick;
            if target_tick < fire_tick {
                let _ = self
                    .countdown
                    .update(target_tick, self.time_signature, self.ppq)?;
                self.current_tick = target_tick;
                break;
            }

            depth += 1;
            if depth > self.max_chain_depth {
                return Err(FollowActionError::ChainDepthExceeded {
                    max_depth: self.max_chain_depth,
                });
            }

            let order = self.scene_order();
            let current_idx = order
                .iter()
                .position(|id| *id == active_id)
                .ok_or(FollowActionError::SceneNotFound(active_id))?;
            let config = self
                .scenes
                .get(&active_id)
                .ok_or(FollowActionError::SceneNotFound(active_id))?
                .config
                .clone();

            let chance_roll = self.rng.next_bound(FULL_BPS as u64)? as u16;
            let weight_roll = self.rng.next_u64();
            let tie_roll = self.rng.next_u64();
            let audit = select_follow_action_branch(&config, chance_roll, weight_roll)?;
            let next_idx =
                resolve_target_index(audit.chosen_kind, current_idx, order.len(), tie_roll)?;
            let next_scene_id = next_idx.map(|i| order[i]);

            let event = TransitionEvent {
                tick: fire_tick,
                from_scene_id: active_id,
                to_scene_id: next_scene_id,
                audit,
                chain_step: depth,
            };
            self.history.push(event.clone());
            emitted.push(event);
            self.current_tick = fire_tick;

            match next_scene_id {
                None => {
                    self.countdown.phase = CountdownPhase::Fired;
                    if matches!(audit.chosen_kind, FollowActionKind::Stop) {
                        self.current_scene_id = None;
                    }
                    break;
                }
                Some(next_id) => {
                    let _ = self.launch_scene(next_id, fire_tick)?;
                }
            }
        }

        Ok(emitted)
    }

    pub fn validate_chain_safety(
        &self,
        allow_self_loop: bool,
    ) -> Result<ChainSafetyReport, FollowActionError> {
        let order = self.scene_order();
        let mut self_loop_scenes = BTreeSet::new();
        let mut dead_end_scenes = BTreeSet::new();
        let mut out_of_range_scenes = BTreeMap::new();

        for (idx, scene_id) in order.iter().enumerate() {
            let scene = self
                .scenes
                .get(scene_id)
                .ok_or(FollowActionError::SceneNotFound(*scene_id))?;
            if !scene.config.enabled {
                dead_end_scenes.insert(*scene_id);
                continue;
            }
            for branch in scene.config.all_branches() {
                if branch.weight == 0 {
                    continue;
                }
                match branch.kind {
                    FollowActionKind::Stop | FollowActionKind::NoAction => {
                        dead_end_scenes.insert(*scene_id);
                    }
                    FollowActionKind::PlayAgain => {
                        self_loop_scenes.insert(*scene_id);
                    }
                    FollowActionKind::JumpToIndex(target) => {
                        if (target as usize) >= order.len() {
                            out_of_range_scenes.insert(*scene_id, target);
                        } else if (target as usize) == idx {
                            self_loop_scenes.insert(*scene_id);
                        }
                    }
                    FollowActionKind::First if idx == 0 => {
                        self_loop_scenes.insert(*scene_id);
                    }
                    FollowActionKind::Last if idx + 1 == order.len() => {
                        self_loop_scenes.insert(*scene_id);
                    }
                    FollowActionKind::Previous if idx == 0 => {
                        self_loop_scenes.insert(*scene_id);
                    }
                    FollowActionKind::Next if idx + 1 == order.len() => {
                        self_loop_scenes.insert(*scene_id);
                    }
                    _ => {}
                }
            }
        }

        if !allow_self_loop && let Some(&first_loop) = self_loop_scenes.first() {
            return Err(FollowActionError::SelfLoopForbidden {
                scene_id: first_loop,
            });
        }

        Ok(ChainSafetyReport {
            total_scenes: order.len(),
            self_loop_scenes,
            dead_end_scenes,
            out_of_range_scenes,
        })
    }

    pub fn simulate_scene_steps(
        &mut self,
        start_scene_id: u32,
        steps: u32,
    ) -> Result<ChainSimulationReport, FollowActionError> {
        let order = self.scene_order();
        if order.is_empty() {
            return Err(FollowActionError::EmptySceneDeck);
        }
        if !self.scenes.contains_key(&start_scene_id) {
            return Err(FollowActionError::SceneNotFound(start_scene_id));
        }

        let mut active_id = start_scene_id;
        let mut counts: BTreeMap<u32, u64> = BTreeMap::new();
        let mut trace = Vec::with_capacity(steps as usize);
        let mut stopped_early = false;
        let mut sim_tick = self.current_tick;

        for step in 1..=steps {
            let current_idx = order
                .iter()
                .position(|id| *id == active_id)
                .ok_or(FollowActionError::SceneNotFound(active_id))?;
            let config = self
                .scenes
                .get(&active_id)
                .ok_or(FollowActionError::SceneNotFound(active_id))?
                .config
                .clone();

            let delay_ticks = config.effective_delay_ticks(None, self.time_signature, self.ppq)?;
            sim_tick = sim_tick
                .checked_add(delay_ticks)
                .ok_or(FollowActionError::ArithmeticOverflow("仿真 tick"))?;
            sim_tick =
                config
                    .quantization
                    .next_quantized_tick(sim_tick, self.time_signature, self.ppq)?;

            let chance_roll = self.rng.next_bound(FULL_BPS as u64)? as u16;
            let weight_roll = self.rng.next_u64();
            let tie_roll = self.rng.next_u64();
            let audit = select_follow_action_branch(&config, chance_roll, weight_roll)?;
            let next_idx =
                resolve_target_index(audit.chosen_kind, current_idx, order.len(), tie_roll)?;
            let next_id = next_idx.map(|i| order[i]);

            trace.push(TransitionEvent {
                tick: sim_tick,
                from_scene_id: active_id,
                to_scene_id: next_id,
                audit,
                chain_step: step,
            });

            match next_id {
                None => {
                    stopped_early = true;
                    break;
                }
                Some(target) => {
                    *counts.entry(target).or_insert(0) += 1;
                    active_id = target;
                }
            }
        }

        let total_visits: u64 = counts.values().sum();
        let mut visit_share_bps = BTreeMap::new();
        if total_visits > 0 {
            for (&id, &cnt) in &counts {
                let share = ((cnt as u128) * (FULL_BPS as u128)) / (total_visits as u128);
                visit_share_bps.insert(id, share as u32);
            }
        }

        Ok(ChainSimulationReport {
            steps_requested: steps,
            steps_executed: trace.len() as u32,
            stopped_early,
            visit_counts: counts,
            visit_share_bps,
            trace,
        })
    }

    pub fn reset_stats(&mut self) {
        self.history.clear();
        self.visit_counts.clear();
    }
}

#[cfg(test)]
mod tests;
