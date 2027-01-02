use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_AUDIT_ENTRIES: usize = 256;
const MAX_CHANCE_PERMILLE: u16 = 1000;
const MIN_TRIGGER_LOOP_COUNT: u32 = 1;
const MIN_CLIP_LENGTH_TICKS: u64 = 1;
const MIN_TICKS_PER_QUARTER: u32 = 24;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowActionSpecError {
    InvalidTimeSignature(String),
    InvalidClipId(String),
    InvalidLoopCount(String),
    InvalidClipLength(String),
    InvalidChancePermille(String),
    InvalidRollPermille(String),
    DuplicateSlotIndex(String),
    SlotNotFound(String),
    EmptyTrackSlots(String),
    ArithmeticOverflow(String),
    RuleNotFound(String),
    StateMismatch(String),
}

impl fmt::Display for FollowActionSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature(msg) => write!(f, "无效拍号配置：{msg}"),
            Self::InvalidClipId(msg) => write!(f, "无效片段标识：{msg}"),
            Self::InvalidLoopCount(msg) => write!(f, "无效循环触发次数：{msg}"),
            Self::InvalidClipLength(msg) => write!(f, "无效片段长度：{msg}"),
            Self::InvalidChancePermille(msg) => write!(f, "无效主动作概率千分比：{msg}"),
            Self::InvalidRollPermille(msg) => write!(f, "无效随机掷值千分比：{msg}"),
            Self::DuplicateSlotIndex(msg) => write!(f, "槽位索引重复：{msg}"),
            Self::SlotNotFound(msg) => write!(f, "未找到指定槽位：{msg}"),
            Self::EmptyTrackSlots(msg) => write!(f, "轨道槽位列表为空：{msg}"),
            Self::ArithmeticOverflow(msg) => write!(f, "量化时间计算溢出：{msg}"),
            Self::RuleNotFound(msg) => write!(f, "未找到后续动作规则：{msg}"),
            Self::StateMismatch(msg) => write!(f, "片段运行状态不匹配：{msg}"),
        }
    }
}

impl std::error::Error for FollowActionSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
    pub ticks_per_quarter: u32,
}

impl TimeSignature {
    pub fn new(
        numerator: u16,
        denominator: u16,
        ticks_per_quarter: u32,
    ) -> Result<Self, FollowActionSpecError> {
        let sig = Self {
            numerator,
            denominator,
            ticks_per_quarter,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(&self) -> Result<(), FollowActionSpecError> {
        if self.numerator == 0 || self.numerator > 64 {
            return Err(FollowActionSpecError::InvalidTimeSignature(String::from(
                "拍号分子必须在 1 到 64 之间",
            )));
        }
        if self.denominator == 0 || !self.denominator.is_power_of_two() || self.denominator > 64 {
            return Err(FollowActionSpecError::InvalidTimeSignature(String::from(
                "拍号分母必须为 1 到 64 之间的 2 的幂",
            )));
        }
        if self.ticks_per_quarter < MIN_TICKS_PER_QUARTER {
            return Err(FollowActionSpecError::InvalidTimeSignature(String::from(
                "每四分音符 tick 数不能小于 24",
            )));
        }
        Ok(())
    }

    pub fn ticks_per_beat(&self) -> Result<u64, FollowActionSpecError> {
        self.validate()?;
        let numerator = u64::from(self.ticks_per_quarter)
            .checked_mul(4)
            .ok_or_else(|| {
                FollowActionSpecError::ArithmeticOverflow(String::from("计算每拍 tick 时溢出"))
            })?;
        let denom = u64::from(self.denominator);
        let beat = numerator / denom;
        if beat == 0 {
            return Err(FollowActionSpecError::InvalidTimeSignature(String::from(
                "拍号分辨率过低导致每拍 tick 为 0",
            )));
        }
        Ok(beat)
    }

    pub fn ticks_per_bar(&self) -> Result<u64, FollowActionSpecError> {
        let beat = self.ticks_per_beat()?;
        beat.checked_mul(u64::from(self.numerator)).ok_or_else(|| {
            FollowActionSpecError::ArithmeticOverflow(String::from("计算每小节 tick 时溢出"))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantizeGrid {
    Immediate,
    Beat1,
    Beat2,
    Bar1,
    Bar2,
    Bar4,
    Bar8,
}

impl QuantizeGrid {
    pub fn step_ticks(&self, time_sig: &TimeSignature) -> Result<u64, FollowActionSpecError> {
        let beat = time_sig.ticks_per_beat()?;
        let bar = time_sig.ticks_per_bar()?;
        match self {
            Self::Immediate => Ok(0),
            Self::Beat1 => Ok(beat),
            Self::Beat2 => beat.checked_mul(2).ok_or_else(|| {
                FollowActionSpecError::ArithmeticOverflow(String::from("两拍量化步长溢出"))
            }),
            Self::Bar1 => Ok(bar),
            Self::Bar2 => bar.checked_mul(2).ok_or_else(|| {
                FollowActionSpecError::ArithmeticOverflow(String::from("两小节量化步长溢出"))
            }),
            Self::Bar4 => bar.checked_mul(4).ok_or_else(|| {
                FollowActionSpecError::ArithmeticOverflow(String::from("四小节量化步长溢出"))
            }),
            Self::Bar8 => bar.checked_mul(8).ok_or_else(|| {
                FollowActionSpecError::ArithmeticOverflow(String::from("八小节量化步长溢出"))
            }),
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Immediate => "立即触发",
            Self::Beat1 => "一拍量化",
            Self::Beat2 => "两拍量化",
            Self::Bar1 => "一小节量化",
            Self::Bar2 => "两小节量化",
            Self::Bar4 => "四小节量化",
            Self::Bar8 => "八小节量化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionKind {
    NoAction,
    Stop,
    PlayAgain,
    NextSlot,
    PreviousSlot,
    FirstSlot,
    LastSlot,
    JumpToSlot { slot_index: usize },
    RandomOther,
    AnySlot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipSlotState {
    Empty,
    Occupied {
        clip_id: String,
        muted: bool,
        locked: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSlotSpec {
    pub slot_index: usize,
    pub state: ClipSlotState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackPolicy {
    PlayAgainOnInvalid,
    StopOnInvalid,
    NextOccupiedOrStop,
    PreviousOccupiedOrStop,
    NearestOccupiedOrStop,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipFollowActionRule {
    pub clip_id: String,
    pub trigger_loop_count: u32,
    pub clip_length_ticks: u64,
    pub quantize: QuantizeGrid,
    pub primary_action: FollowActionKind,
    pub fallback_action: Option<FollowActionKind>,
    pub fallback_policy: FallbackPolicy,
    pub chance_permille: u16,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopProgressState {
    pub clip_id: String,
    pub current_slot: usize,
    pub completed_loops: u32,
    pub current_tick: u64,
    pub triggered_at_loop: Option<u32>,
    pub armed_fire_tick: Option<u64>,
    pub cancelled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedTarget {
    NoAction,
    Stop,
    ReplayCurrent { slot_index: usize },
    LaunchSlot { slot_index: usize, clip_id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackReason {
    TargetOutOfRange,
    TargetSlotEmpty,
    TargetSlotMuted,
    TargetSlotLocked,
    NoOtherOccupiedSlot,
    SecondaryChanceSelected,
}

impl FallbackReason {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::TargetOutOfRange => "目标槽位超出轨道范围",
            Self::TargetSlotEmpty => "目标槽位为空",
            Self::TargetSlotMuted => "目标槽位已静音",
            Self::TargetSlotLocked => "目标槽位已锁定",
            Self::NoOtherOccupiedSlot => "不存在其他可用片段槽位",
            Self::SecondaryChanceSelected => "按概率切换为备选后续动作",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionDecision {
    pub source_clip_id: String,
    pub source_slot: usize,
    pub completed_loops: u32,
    pub natural_loop_end_tick: u64,
    pub scheduled_fire_tick: u64,
    pub quantize: QuantizeGrid,
    pub quantization_offset_ticks: u64,
    pub selected_action: FollowActionKind,
    pub resolved_target: ResolvedTarget,
    pub used_fallback: bool,
    pub fallback_reason: Option<FallbackReason>,
    pub warning_messages: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FollowActionAuditEntry {
    pub sequence_id: u64,
    pub source_clip_id: String,
    pub source_slot: usize,
    pub scheduled_fire_tick: u64,
    pub resolved_target: ResolvedTarget,
    pub used_fallback: bool,
    pub fallback_reason: Option<FallbackReason>,
}

pub fn align_tick_to_quantize(
    tick: u64,
    quantize: QuantizeGrid,
    time_sig: &TimeSignature,
) -> Result<u64, FollowActionSpecError> {
    let step = quantize.step_ticks(time_sig)?;
    if step == 0 {
        return Ok(tick);
    }
    let remainder = tick % step;
    if remainder == 0 {
        return Ok(tick);
    }
    let delta = step - remainder;
    tick.checked_add(delta).ok_or_else(|| {
        FollowActionSpecError::ArithmeticOverflow(String::from("量化边界对齐时 tick 溢出"))
    })
}

pub fn validate_rule(rule: &ClipFollowActionRule) -> Result<(), FollowActionSpecError> {
    if rule.clip_id.trim().is_empty() {
        return Err(FollowActionSpecError::InvalidClipId(String::from(
            "片段标识不能为空或全为空白字符",
        )));
    }
    if rule.trigger_loop_count < MIN_TRIGGER_LOOP_COUNT {
        return Err(FollowActionSpecError::InvalidLoopCount(String::from(
            "触发后续动作的循环次数必须大于等于 1",
        )));
    }
    if rule.clip_length_ticks < MIN_CLIP_LENGTH_TICKS {
        return Err(FollowActionSpecError::InvalidClipLength(String::from(
            "片段长度 tick 数必须大于等于 1",
        )));
    }
    if rule.chance_permille > MAX_CHANCE_PERMILLE {
        return Err(FollowActionSpecError::InvalidChancePermille(String::from(
            "主动作概率千分比必须在 0 到 1000 之间",
        )));
    }
    Ok(())
}

pub struct FollowActionScheduler {
    time_sig: TimeSignature,
    slots: BTreeMap<usize, ClipSlotSpec>,
    rules: BTreeMap<String, ClipFollowActionRule>,
    states: BTreeMap<String, LoopProgressState>,
    audit: Vec<FollowActionAuditEntry>,
    next_sequence_id: u64,
}

impl FollowActionScheduler {
    pub fn new(time_sig: TimeSignature) -> Result<Self, FollowActionSpecError> {
        time_sig.validate()?;
        Ok(Self {
            time_sig,
            slots: BTreeMap::new(),
            rules: BTreeMap::new(),
            states: BTreeMap::new(),
            audit: Vec::new(),
            next_sequence_id: 1,
        })
    }

    pub fn time_signature(&self) -> &TimeSignature {
        &self.time_sig
    }

    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn set_slots(&mut self, slots: Vec<ClipSlotSpec>) -> Result<(), FollowActionSpecError> {
        if slots.is_empty() {
            return Err(FollowActionSpecError::EmptyTrackSlots(String::from(
                "至少需要提供一个轨道槽位",
            )));
        }
        let mut map = BTreeMap::new();
        for slot in slots {
            if let ClipSlotState::Occupied { ref clip_id, .. } = slot.state {
                if clip_id.trim().is_empty() {
                    return Err(FollowActionSpecError::InvalidClipId(String::from(
                        "已占用槽位的片段标识不能为空",
                    )));
                }
            }
            if map.contains_key(&slot.slot_index) {
                return Err(FollowActionSpecError::DuplicateSlotIndex(format!(
                    "槽位 {} 重复定义",
                    slot.slot_index
                )));
            }
            map.insert(slot.slot_index, slot);
        }
        self.slots = map;
        Ok(())
    }

    pub fn register_rule(
        &mut self,
        rule: ClipFollowActionRule,
    ) -> Result<(), FollowActionSpecError> {
        validate_rule(&rule)?;
        self.rules.insert(rule.clip_id.clone(), rule);
        Ok(())
    }

    pub fn remove_rule(
        &mut self,
        clip_id: &str,
    ) -> Result<ClipFollowActionRule, FollowActionSpecError> {
        self.rules.remove(clip_id).ok_or_else(|| {
            FollowActionSpecError::RuleNotFound(format!("片段 {clip_id} 未配置规则"))
        })
    }

    pub fn start_clip(
        &mut self,
        clip_id: &str,
        current_slot: usize,
        start_tick: u64,
    ) -> Result<(), FollowActionSpecError> {
        if clip_id.trim().is_empty() {
            return Err(FollowActionSpecError::InvalidClipId(String::from(
                "启动片段标识不能为空",
            )));
        }
        if !self.slots.contains_key(&current_slot) {
            return Err(FollowActionSpecError::SlotNotFound(format!(
                "起始槽位 {current_slot} 不存在"
            )));
        }
        self.states.insert(
            clip_id.to_owned(),
            LoopProgressState {
                clip_id: clip_id.to_owned(),
                current_slot,
                completed_loops: 0,
                current_tick: start_tick,
                triggered_at_loop: None,
                armed_fire_tick: None,
                cancelled: false,
            },
        );
        Ok(())
    }

    pub fn cancel_pending(&mut self, clip_id: &str) -> Result<bool, FollowActionSpecError> {
        let state = self.states.get_mut(clip_id).ok_or_else(|| {
            FollowActionSpecError::StateMismatch(format!("片段 {clip_id} 尚未进入播放状态"))
        })?;
        let had_armed = state.armed_fire_tick.is_some();
        state.armed_fire_tick = None;
        state.cancelled = true;
        Ok(had_armed)
    }

    pub fn active_clip_ids(&self) -> BTreeSet<String> {
        self.states.keys().cloned().collect()
    }

    pub fn audit_log(&self) -> &[FollowActionAuditEntry] {
        &self.audit
    }

    pub fn clear_audit_log(&mut self) {
        self.audit.clear();
    }

    pub fn advance_loop_completion(
        &mut self,
        clip_id: &str,
        completed_loops: u32,
        loop_end_tick: u64,
        roll_permille: u16,
        selector_seed: u64,
    ) -> Result<Option<FollowActionDecision>, FollowActionSpecError> {
        if roll_permille >= MAX_CHANCE_PERMILLE {
            return Err(FollowActionSpecError::InvalidRollPermille(String::from(
                "随机掷值千分比必须在 0 到 999 之间",
            )));
        }
        let rule = self.rules.get(clip_id).cloned().ok_or_else(|| {
            FollowActionSpecError::RuleNotFound(format!("片段 {clip_id} 未配置规则"))
        })?;
        let current_slot = {
            let state = self.states.get_mut(clip_id).ok_or_else(|| {
                FollowActionSpecError::StateMismatch(format!("片段 {clip_id} 尚未进入播放状态"))
            })?;
            if state.cancelled {
                return Ok(None);
            }
            if completed_loops < state.completed_loops {
                return Err(FollowActionSpecError::StateMismatch(String::from(
                    "循环完成计数不能回退",
                )));
            }
            state.completed_loops = completed_loops;
            state.current_tick = loop_end_tick;
            if state.triggered_at_loop == Some(completed_loops) {
                return Ok(None);
            }
            state.current_slot
        };

        if !rule.enabled || completed_loops < rule.trigger_loop_count {
            return Ok(None);
        }

        let decision = self.evaluate_action(
            &rule,
            current_slot,
            completed_loops,
            loop_end_tick,
            roll_permille,
            selector_seed,
        )?;

        if let Some(state) = self.states.get_mut(clip_id) {
            state.triggered_at_loop = Some(completed_loops);
            state.armed_fire_tick = Some(decision.scheduled_fire_tick);
        }

        self.push_audit(FollowActionAuditEntry {
            sequence_id: self.next_sequence_id,
            source_clip_id: decision.source_clip_id.clone(),
            source_slot: decision.source_slot,
            scheduled_fire_tick: decision.scheduled_fire_tick,
            resolved_target: decision.resolved_target.clone(),
            used_fallback: decision.used_fallback,
            fallback_reason: decision.fallback_reason,
        });
        self.next_sequence_id = self.next_sequence_id.saturating_add(1);

        Ok(Some(decision))
    }

    pub fn evaluate_action(
        &self,
        rule: &ClipFollowActionRule,
        current_slot: usize,
        completed_loops: u32,
        loop_end_tick: u64,
        roll_permille: u16,
        selector_seed: u64,
    ) -> Result<FollowActionDecision, FollowActionSpecError> {
        validate_rule(rule)?;
        if roll_permille >= MAX_CHANCE_PERMILLE {
            return Err(FollowActionSpecError::InvalidRollPermille(String::from(
                "随机掷值千分比必须在 0 到 999 之间",
            )));
        }
        if !self.slots.contains_key(&current_slot) {
            return Err(FollowActionSpecError::SlotNotFound(format!(
                "当前槽位 {current_slot} 不存在"
            )));
        }

        let scheduled_fire_tick =
            align_tick_to_quantize(loop_end_tick, rule.quantize, &self.time_sig)?;
        let quantization_offset_ticks = scheduled_fire_tick.saturating_sub(loop_end_tick);

        let mut selected_action = rule.primary_action;
        let mut used_fallback = false;
        let mut fallback_reason = None;
        let mut warning_messages = Vec::new();

        if roll_permille >= rule.chance_permille {
            if let Some(alt_action) = rule.fallback_action {
                selected_action = alt_action;
                used_fallback = true;
                fallback_reason = Some(FallbackReason::SecondaryChanceSelected);
                warning_messages.push(String::from(
                    FallbackReason::SecondaryChanceSelected.label_zh(),
                ));
            }
        }

        let (initial_target, invalid_reason) =
            self.resolve_target(selected_action, current_slot, selector_seed);

        let resolved_target = if let Some(reason) = invalid_reason {
            let (fb_target, fb_reason, fb_used) =
                self.apply_fallback_policy(rule.fallback_policy, current_slot, reason);
            used_fallback = used_fallback || fb_used;
            fallback_reason = Some(fb_reason);
            warning_messages.push(String::from(fb_reason.label_zh()));
            fb_target
        } else {
            initial_target
        };

        Ok(FollowActionDecision {
            source_clip_id: rule.clip_id.clone(),
            source_slot: current_slot,
            completed_loops,
            natural_loop_end_tick: loop_end_tick,
            scheduled_fire_tick,
            quantize: rule.quantize,
            quantization_offset_ticks,
            selected_action,
            resolved_target,
            used_fallback,
            fallback_reason,
            warning_messages,
        })
    }

    fn slot_launchable(&self, slot_index: usize) -> Result<String, FallbackReason> {
        let Some(slot) = self.slots.get(&slot_index) else {
            return Err(FallbackReason::TargetOutOfRange);
        };
        match &slot.state {
            ClipSlotState::Empty => Err(FallbackReason::TargetSlotEmpty),
            ClipSlotState::Occupied {
                clip_id,
                muted,
                locked,
            } => {
                if *muted {
                    return Err(FallbackReason::TargetSlotMuted);
                }
                if *locked {
                    return Err(FallbackReason::TargetSlotLocked);
                }
                Ok(clip_id.clone())
            }
        }
    }

    fn occupied_indices(&self, exclude: Option<usize>) -> Vec<usize> {
        let mut list = Vec::new();
        for (&idx, slot) in &self.slots {
            if Some(idx) == exclude {
                continue;
            }
            if let ClipSlotState::Occupied {
                muted: false,
                locked: false,
                ..
            } = slot.state
            {
                list.push(idx);
            }
        }
        list
    }

    pub fn resolve_target(
        &self,
        action: FollowActionKind,
        current_slot: usize,
        selector_seed: u64,
    ) -> (ResolvedTarget, Option<FallbackReason>) {
        match action {
            FollowActionKind::NoAction => (ResolvedTarget::NoAction, None),
            FollowActionKind::Stop => (ResolvedTarget::Stop, None),
            FollowActionKind::PlayAgain => (
                ResolvedTarget::ReplayCurrent {
                    slot_index: current_slot,
                },
                None,
            ),
            FollowActionKind::NextSlot => {
                let target = current_slot.saturating_add(1);
                match self.slot_launchable(target) {
                    Ok(clip_id) => (
                        ResolvedTarget::LaunchSlot {
                            slot_index: target,
                            clip_id,
                        },
                        None,
                    ),
                    Err(reason) => (ResolvedTarget::Stop, Some(reason)),
                }
            }
            FollowActionKind::PreviousSlot => {
                if current_slot == 0 {
                    return (ResolvedTarget::Stop, Some(FallbackReason::TargetOutOfRange));
                }
                let target = current_slot - 1;
                match self.slot_launchable(target) {
                    Ok(clip_id) => (
                        ResolvedTarget::LaunchSlot {
                            slot_index: target,
                            clip_id,
                        },
                        None,
                    ),
                    Err(reason) => (ResolvedTarget::Stop, Some(reason)),
                }
            }
            FollowActionKind::FirstSlot => {
                let Some((&target, _)) = self.slots.first_key_value() else {
                    return (ResolvedTarget::Stop, Some(FallbackReason::TargetOutOfRange));
                };
                match self.slot_launchable(target) {
                    Ok(clip_id) => (
                        ResolvedTarget::LaunchSlot {
                            slot_index: target,
                            clip_id,
                        },
                        None,
                    ),
                    Err(reason) => (ResolvedTarget::Stop, Some(reason)),
                }
            }
            FollowActionKind::LastSlot => {
                let Some((&target, _)) = self.slots.last_key_value() else {
                    return (ResolvedTarget::Stop, Some(FallbackReason::TargetOutOfRange));
                };
                match self.slot_launchable(target) {
                    Ok(clip_id) => (
                        ResolvedTarget::LaunchSlot {
                            slot_index: target,
                            clip_id,
                        },
                        None,
                    ),
                    Err(reason) => (ResolvedTarget::Stop, Some(reason)),
                }
            }
            FollowActionKind::JumpToSlot { slot_index } => match self.slot_launchable(slot_index) {
                Ok(clip_id) => (
                    ResolvedTarget::LaunchSlot {
                        slot_index,
                        clip_id,
                    },
                    None,
                ),
                Err(reason) => (ResolvedTarget::Stop, Some(reason)),
            },
            FollowActionKind::RandomOther => {
                let candidates = self.occupied_indices(Some(current_slot));
                if candidates.is_empty() {
                    return (
                        ResolvedTarget::Stop,
                        Some(FallbackReason::NoOtherOccupiedSlot),
                    );
                }
                let pick_pos = (selector_seed as usize) % candidates.len();
                let target = candidates[pick_pos];
                match self.slot_launchable(target) {
                    Ok(clip_id) => (
                        ResolvedTarget::LaunchSlot {
                            slot_index: target,
                            clip_id,
                        },
                        None,
                    ),
                    Err(reason) => (ResolvedTarget::Stop, Some(reason)),
                }
            }
            FollowActionKind::AnySlot => {
                let candidates = self.occupied_indices(None);
                if candidates.is_empty() {
                    return (
                        ResolvedTarget::Stop,
                        Some(FallbackReason::NoOtherOccupiedSlot),
                    );
                }
                let pick_pos = (selector_seed as usize) % candidates.len();
                let target = candidates[pick_pos];
                match self.slot_launchable(target) {
                    Ok(clip_id) => (
                        ResolvedTarget::LaunchSlot {
                            slot_index: target,
                            clip_id,
                        },
                        None,
                    ),
                    Err(reason) => (ResolvedTarget::Stop, Some(reason)),
                }
            }
        }
    }

    pub fn apply_fallback_policy(
        &self,
        policy: FallbackPolicy,
        current_slot: usize,
        initial_reason: FallbackReason,
    ) -> (ResolvedTarget, FallbackReason, bool) {
        match policy {
            FallbackPolicy::PlayAgainOnInvalid => (
                ResolvedTarget::ReplayCurrent {
                    slot_index: current_slot,
                },
                initial_reason,
                true,
            ),
            FallbackPolicy::StopOnInvalid => (ResolvedTarget::Stop, initial_reason, true),
            FallbackPolicy::NextOccupiedOrStop => {
                for (&idx, _) in self.slots.range((current_slot.saturating_add(1))..) {
                    if let Ok(clip_id) = self.slot_launchable(idx) {
                        return (
                            ResolvedTarget::LaunchSlot {
                                slot_index: idx,
                                clip_id,
                            },
                            initial_reason,
                            true,
                        );
                    }
                }
                (ResolvedTarget::Stop, initial_reason, true)
            }
            FallbackPolicy::PreviousOccupiedOrStop => {
                for (&idx, _) in self.slots.range(..current_slot).rev() {
                    if let Ok(clip_id) = self.slot_launchable(idx) {
                        return (
                            ResolvedTarget::LaunchSlot {
                                slot_index: idx,
                                clip_id,
                            },
                            initial_reason,
                            true,
                        );
                    }
                }
                (ResolvedTarget::Stop, initial_reason, true)
            }
            FallbackPolicy::NearestOccupiedOrStop => {
                let candidates = self.occupied_indices(Some(current_slot));
                let mut best: Option<(usize, usize)> = None;
                for idx in candidates {
                    let dist = idx.abs_diff(current_slot);
                    match best {
                        None => best = Some((dist, idx)),
                        Some((best_dist, best_idx)) => {
                            if dist < best_dist || (dist == best_dist && idx < best_idx) {
                                best = Some((dist, idx));
                            }
                        }
                    }
                }
                if let Some((_, target)) = best {
                    if let Ok(clip_id) = self.slot_launchable(target) {
                        return (
                            ResolvedTarget::LaunchSlot {
                                slot_index: target,
                                clip_id,
                            },
                            initial_reason,
                            true,
                        );
                    }
                }
                (ResolvedTarget::Stop, initial_reason, true)
            }
        }
    }

    fn push_audit(&mut self, entry: FollowActionAuditEntry) {
        if self.audit.len() >= MAX_AUDIT_ENTRIES {
            let overflow = self.audit.len() + 1 - MAX_AUDIT_ENTRIES;
            self.audit.drain(0..overflow);
        }
        self.audit.push(entry);
    }
}

#[cfg(test)]
mod tests;
