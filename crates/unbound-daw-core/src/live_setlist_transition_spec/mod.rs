use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 300.0;
const MIN_BEATS_PER_BAR: u8 = 1;
const MAX_BEATS_PER_BAR: u8 = 32;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_TAIL_BUDGET_MS: u64 = 4_000;
const MAX_TAIL_BUDGET_MS: u64 = 30_000;
const MIN_FADE_OUT_MS: u64 = 50;
const MAX_FADE_OUT_MS: u64 = 15_000;
const DEFAULT_FADE_OUT_MS: u64 = 1_500;
const MAX_PRELOAD_SLOTS: usize = 4;
const MAX_SETLIST_ENTRIES: usize = 256;
const MIN_SAFETY_LOCK_HOLD_MS: u64 = 100;
const MAX_SAFETY_LOCK_HOLD_MS: u64 = 10_000;
const MAX_ENTRY_TITLE_BYTES: usize = 128;
const MAX_MEMORY_BUDGET_BYTES: u64 = 4 * 1024 * 1024 * 1024;
const MS_PER_MINUTE: f64 = 60_000.0;
const MS_PER_SECOND: f64 = 1_000.0;
const MAX_QUANTIZE_BARS: u32 = 16;
const BOUNDARY_EPSILON: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuantizeGrid {
    Immediate,
    NextBeat,
    NextBar,
    NextTwoBars,
    NextFourBars,
    CustomBars(u32),
}

impl QuantizeGrid {
    pub fn validate(&self) -> Result<(), TransitionError> {
        if let Self::CustomBars(bars) = self
            && (*bars == 0 || *bars > MAX_QUANTIZE_BARS)
        {
            return Err(TransitionError::InvalidQuantizeBars);
        }
        Ok(())
    }

    pub fn bars_interval(&self) -> Option<u32> {
        match self {
            Self::Immediate | Self::NextBeat => None,
            Self::NextBar => Some(1),
            Self::NextTwoBars => Some(2),
            Self::NextFourBars => Some(4),
            Self::CustomBars(bars) => Some(*bars),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    Exponential,
    SCurve,
}

impl FadeCurve {
    pub fn gain_at(&self, progress: f64) -> f64 {
        if !progress.is_finite() {
            return 0.0;
        }
        let clamped = progress.clamp(0.0, 1.0);
        let remaining = 1.0 - clamped;
        match self {
            Self::Linear => remaining,
            Self::EqualPower => (clamped * std::f64::consts::FRAC_PI_2).cos(),
            Self::Exponential => remaining * remaining,
            Self::SCurve => {
                let smooth = clamped * clamped * (3.0 - 2.0 * clamped);
                1.0 - smooth
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreloadState {
    Idle,
    Preloading { progress_pct: u8 },
    Ready,
    Active,
    TailDraining { remaining_ms: u64 },
    Faulted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafetyLockMode {
    Unlocked,
    Armed { required_hold_ms: u64 },
    HardLocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransitionError {
    InvalidTempoBpm,
    InvalidTimeSignature,
    InvalidSampleRate,
    InvalidQuantizeBars,
    EmptySetlist,
    SetlistFull,
    DuplicateEntryId { id: u64 },
    EntryNotFound { id: u64 },
    InvalidEntryTitle,
    InvalidTailBudget,
    InvalidFadeDuration,
    FadeExceedsTailBudget,
    InvalidMemoryBudget,
    PreloadSlotLimitExceeded,
    MemoryBudgetExceeded,
    EntryNotPreloaded { id: u64 },
    InvalidStateTransition,
    InvalidProgress,
    InvalidSafetyLockHold,
    SafetyLockBlocked,
    HoldDurationInsufficient,
    SameTargetEntry { id: u64 },
    NonFinitePosition,
}

impl fmt::Display for TransitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempoBpm => f.write_str("曲目速度超出有效范围（仅支持 20 至 300 BPM）"),
            Self::InvalidTimeSignature => f.write_str("拍号参数无效，每小节拍数须在 1 至 32 之间"),
            Self::InvalidSampleRate => {
                f.write_str("采样率超出支持范围（仅支持 8000 至 384000 Hz）")
            }
            Self::InvalidQuantizeBars => f.write_str("自定义量化小节数无效（须在 1 至 16 之间）"),
            Self::EmptySetlist => f.write_str("曲目单为空，无法执行切换规划"),
            Self::SetlistFull => f.write_str("曲目单条目数已达到上限（最多 256 首）"),
            Self::DuplicateEntryId { id } => {
                write!(f, "曲目条目编号 {id} 已存在，请勿重复添加")
            }
            Self::EntryNotFound { id } => write!(f, "未找到编号为 {id} 的曲目条目"),
            Self::InvalidEntryTitle => f.write_str("曲目名称不能为空且长度不得超过 128 字节"),
            Self::InvalidTailBudget => {
                f.write_str("混响尾音保留预算超出有效范围（不得超过 30000 毫秒）")
            }
            Self::InvalidFadeDuration => {
                f.write_str("淡出时长超出有效范围（须在 50 至 15000 毫秒之间）")
            }
            Self::FadeExceedsTailBudget => f.write_str("淡出时长不得大于混响尾音保留预算"),
            Self::InvalidMemoryBudget => {
                f.write_str("预加载内存预算无效（须大于 0 且不超过 4 GiB）")
            }
            Self::PreloadSlotLimitExceeded => {
                f.write_str("同时预加载的曲目数量已达到槽位上限（最多 4 首）")
            }
            Self::MemoryBudgetExceeded => f.write_str("预加载所需内存超出当前预算上限"),
            Self::EntryNotPreloaded { id } => {
                write!(f, "目标曲目 {id} 尚未完成预加载，禁止无缝切歌")
            }
            Self::InvalidStateTransition => f.write_str("预加载状态机不允许当前状态迁移"),
            Self::InvalidProgress => f.write_str("预加载进度百分比无效（须在 0 至 100 之间）"),
            Self::InvalidSafetyLockHold => {
                f.write_str("防误切锁按住确认时长无效（须在 100 至 10000 毫秒之间）")
            }
            Self::SafetyLockBlocked => f.write_str("当前处于防误切锁定状态，切歌请求已被拦截"),
            Self::HoldDurationInsufficient => {
                f.write_str("确认按住时长不足，防误切锁未放行切歌请求")
            }
            Self::SameTargetEntry { id } => {
                write!(f, "目标曲目 {id} 与当前播放曲目相同，无需切换")
            }
            Self::NonFinitePosition => f.write_str("播放头位置包含非有限数值，无法计算量化触发点"),
        }
    }
}

impl Error for TransitionError {}

#[derive(Clone, Debug, PartialEq)]
pub struct SetlistEntry {
    pub id: u64,
    pub title: String,
    pub tempo_bpm: f64,
    pub beats_per_bar: u8,
    pub tail_budget_ms: u64,
    pub fade_out_ms: u64,
    pub fade_curve: FadeCurve,
    pub memory_bytes: u64,
    pub quantize_grid: QuantizeGrid,
}

impl SetlistEntry {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        id: u64,
        title: impl Into<String>,
        tempo_bpm: f64,
        beats_per_bar: u8,
        tail_budget_ms: u64,
        fade_out_ms: u64,
        fade_curve: FadeCurve,
        memory_bytes: u64,
        quantize_grid: QuantizeGrid,
    ) -> Result<Self, TransitionError> {
        let entry = Self {
            id,
            title: title.into(),
            tempo_bpm,
            beats_per_bar,
            tail_budget_ms,
            fade_out_ms,
            fade_curve,
            memory_bytes,
            quantize_grid,
        };
        entry.validate()?;
        Ok(entry)
    }

    pub fn validate(&self) -> Result<(), TransitionError> {
        if self.title.trim().is_empty() || self.title.len() > MAX_ENTRY_TITLE_BYTES {
            return Err(TransitionError::InvalidEntryTitle);
        }
        if !self.tempo_bpm.is_finite()
            || self.tempo_bpm < MIN_TEMPO_BPM
            || self.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(TransitionError::InvalidTempoBpm);
        }
        if self.beats_per_bar < MIN_BEATS_PER_BAR || self.beats_per_bar > MAX_BEATS_PER_BAR {
            return Err(TransitionError::InvalidTimeSignature);
        }
        if self.tail_budget_ms > MAX_TAIL_BUDGET_MS {
            return Err(TransitionError::InvalidTailBudget);
        }
        if self.fade_out_ms < MIN_FADE_OUT_MS || self.fade_out_ms > MAX_FADE_OUT_MS {
            return Err(TransitionError::InvalidFadeDuration);
        }
        if self.fade_out_ms > self.tail_budget_ms {
            return Err(TransitionError::FadeExceedsTailBudget);
        }
        self.quantize_grid.validate()?;
        Ok(())
    }

    pub fn beat_duration_ms(&self) -> Result<f64, TransitionError> {
        self.validate()?;
        Ok(MS_PER_MINUTE / self.tempo_bpm)
    }

    pub fn bar_duration_ms(&self) -> Result<f64, TransitionError> {
        Ok(self.beat_duration_ms()? * f64::from(self.beats_per_bar))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailBudgetPolicy {
    pub max_tail_ms: u64,
    pub default_fade_out_ms: u64,
    pub preserve_reverb_tail: bool,
    pub allow_tail_overlap: bool,
}

impl Default for TailBudgetPolicy {
    fn default() -> Self {
        Self {
            max_tail_ms: DEFAULT_TAIL_BUDGET_MS,
            default_fade_out_ms: DEFAULT_FADE_OUT_MS,
            preserve_reverb_tail: true,
            allow_tail_overlap: true,
        }
    }
}

impl TailBudgetPolicy {
    pub fn validate(&self) -> Result<(), TransitionError> {
        if self.max_tail_ms > MAX_TAIL_BUDGET_MS {
            return Err(TransitionError::InvalidTailBudget);
        }
        if self.default_fade_out_ms < MIN_FADE_OUT_MS || self.default_fade_out_ms > MAX_FADE_OUT_MS
        {
            return Err(TransitionError::InvalidFadeDuration);
        }
        if self.default_fade_out_ms > self.max_tail_ms {
            return Err(TransitionError::FadeExceedsTailBudget);
        }
        Ok(())
    }

    pub fn compute_drain_plan(
        &self,
        entry: &SetlistEntry,
    ) -> Result<TailDrainPlan, TransitionError> {
        self.validate()?;
        entry.validate()?;
        let preserved_tail_ms = if self.preserve_reverb_tail {
            entry.tail_budget_ms.min(self.max_tail_ms)
        } else {
            0
        };
        let fade_out_ms = entry
            .fade_out_ms
            .min(self.default_fade_out_ms.max(MIN_FADE_OUT_MS));
        let release_after_ms = preserved_tail_ms.max(fade_out_ms);
        Ok(TailDrainPlan {
            entry_id: entry.id,
            preserved_tail_ms,
            fade_out_ms,
            fade_curve: entry.fade_curve,
            release_after_ms,
            overlap_allowed: self.allow_tail_overlap,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TailDrainPlan {
    pub entry_id: u64,
    pub preserved_tail_ms: u64,
    pub fade_out_ms: u64,
    pub fade_curve: FadeCurve,
    pub release_after_ms: u64,
    pub overlap_allowed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuantizedTriggerPoint {
    pub source_beat: f64,
    pub trigger_beat: f64,
    pub trigger_bar_index: u64,
    pub wait_beats: f64,
    pub wait_ms: f64,
    pub trigger_sample_offset: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransitionPlan {
    pub from_entry_id: Option<u64>,
    pub to_entry_id: u64,
    pub trigger: QuantizedTriggerPoint,
    pub tail_drain: Option<TailDrainPlan>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafetyLockController {
    mode: SafetyLockMode,
}

impl SafetyLockController {
    pub fn new(mode: SafetyLockMode) -> Result<Self, TransitionError> {
        let controller = Self { mode };
        controller.set_mode_validated(mode)?;
        Ok(controller)
    }

    pub fn mode(&self) -> SafetyLockMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: SafetyLockMode) -> Result<(), TransitionError> {
        self.set_mode_validated(mode)?;
        self.mode = mode;
        Ok(())
    }

    pub fn authorize_switch(
        &self,
        hold_ms: u64,
        force_override: bool,
    ) -> Result<(), TransitionError> {
        match self.mode {
            SafetyLockMode::Unlocked => Ok(()),
            SafetyLockMode::Armed { required_hold_ms } => {
                if force_override || hold_ms >= required_hold_ms {
                    Ok(())
                } else {
                    Err(TransitionError::HoldDurationInsufficient)
                }
            }
            SafetyLockMode::HardLocked => {
                if force_override {
                    Ok(())
                } else {
                    Err(TransitionError::SafetyLockBlocked)
                }
            }
        }
    }

    fn set_mode_validated(&self, mode: SafetyLockMode) -> Result<(), TransitionError> {
        if let SafetyLockMode::Armed { required_hold_ms } = mode
            && !(MIN_SAFETY_LOCK_HOLD_MS..=MAX_SAFETY_LOCK_HOLD_MS).contains(&required_hold_ms)
        {
            return Err(TransitionError::InvalidSafetyLockHold);
        }
        Ok(())
    }
}

pub fn compute_quantized_trigger(
    current_beat: f64,
    tempo_bpm: f64,
    beats_per_bar: u8,
    sample_rate_hz: u32,
    grid: QuantizeGrid,
) -> Result<QuantizedTriggerPoint, TransitionError> {
    if !current_beat.is_finite() || current_beat < 0.0 {
        return Err(TransitionError::NonFinitePosition);
    }
    if !tempo_bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&tempo_bpm) {
        return Err(TransitionError::InvalidTempoBpm);
    }
    if !(MIN_BEATS_PER_BAR..=MAX_BEATS_PER_BAR).contains(&beats_per_bar) {
        return Err(TransitionError::InvalidTimeSignature);
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(TransitionError::InvalidSampleRate);
    }
    grid.validate()?;

    let wait_beats = match grid {
        QuantizeGrid::Immediate => 0.0,
        QuantizeGrid::NextBeat => {
            let remainder = current_beat.fract();
            if remainder <= BOUNDARY_EPSILON || (1.0 - remainder) <= BOUNDARY_EPSILON {
                0.0
            } else {
                1.0 - remainder
            }
        }
        QuantizeGrid::NextBar
        | QuantizeGrid::NextTwoBars
        | QuantizeGrid::NextFourBars
        | QuantizeGrid::CustomBars(_) => {
            let interval_bars = match grid.bars_interval() {
                Some(bars) => bars,
                None => 1,
            };
            let cycle_beats = f64::from(beats_per_bar) * f64::from(interval_bars);
            let remainder = current_beat % cycle_beats;
            if remainder <= BOUNDARY_EPSILON || (cycle_beats - remainder) <= BOUNDARY_EPSILON {
                0.0
            } else {
                cycle_beats - remainder
            }
        }
    };

    let trigger_beat = current_beat + wait_beats;
    let trigger_bar_index =
        ((trigger_beat / f64::from(beats_per_bar)) + BOUNDARY_EPSILON).floor() as u64;
    let wait_ms = wait_beats * (MS_PER_MINUTE / tempo_bpm);
    let trigger_sample_offset =
        ((wait_ms / MS_PER_SECOND) * f64::from(sample_rate_hz)).round() as u64;

    Ok(QuantizedTriggerPoint {
        source_beat: current_beat,
        trigger_beat,
        trigger_bar_index,
        wait_beats,
        wait_ms,
        trigger_sample_offset,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PreloadSlot {
    state: PreloadState,
    reserved_bytes: u64,
}

#[derive(Clone, Debug)]
pub struct SetlistTransitionEngine {
    entries: BTreeMap<u64, SetlistEntry>,
    order: Vec<u64>,
    preload_slots: BTreeMap<u64, PreloadSlot>,
    active_entry_id: Option<u64>,
    memory_budget_bytes: u64,
    sample_rate_hz: u32,
    tail_policy: TailBudgetPolicy,
    safety_lock: SafetyLockController,
}

impl SetlistTransitionEngine {
    pub fn new(
        sample_rate_hz: u32,
        memory_budget_bytes: u64,
        tail_policy: TailBudgetPolicy,
        lock_mode: SafetyLockMode,
    ) -> Result<Self, TransitionError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(TransitionError::InvalidSampleRate);
        }
        if memory_budget_bytes == 0 || memory_budget_bytes > MAX_MEMORY_BUDGET_BYTES {
            return Err(TransitionError::InvalidMemoryBudget);
        }
        tail_policy.validate()?;
        let safety_lock = SafetyLockController::new(lock_mode)?;
        Ok(Self {
            entries: BTreeMap::new(),
            order: Vec::new(),
            preload_slots: BTreeMap::new(),
            active_entry_id: None,
            memory_budget_bytes,
            sample_rate_hz,
            tail_policy,
            safety_lock,
        })
    }

    pub fn add_entry(&mut self, entry: SetlistEntry) -> Result<(), TransitionError> {
        entry.validate()?;
        if self.entries.len() >= MAX_SETLIST_ENTRIES {
            return Err(TransitionError::SetlistFull);
        }
        if self.entries.contains_key(&entry.id) {
            return Err(TransitionError::DuplicateEntryId { id: entry.id });
        }
        self.order.push(entry.id);
        self.entries.insert(entry.id, entry);
        Ok(())
    }

    pub fn entry(&self, id: u64) -> Option<&SetlistEntry> {
        self.entries.get(&id)
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }

    pub fn ordered_ids(&self) -> &[u64] {
        &self.order
    }

    pub fn active_entry_id(&self) -> Option<u64> {
        self.active_entry_id
    }

    pub fn safety_lock_mode(&self) -> SafetyLockMode {
        self.safety_lock.mode()
    }

    pub fn set_safety_lock_mode(&mut self, mode: SafetyLockMode) -> Result<(), TransitionError> {
        self.safety_lock.set_mode(mode)
    }

    pub fn used_memory_bytes(&self) -> u64 {
        self.preload_slots
            .values()
            .fold(0u64, |acc, slot| acc.saturating_add(slot.reserved_bytes))
    }

    pub fn preload_state(&self, id: u64) -> Option<PreloadState> {
        if !self.entries.contains_key(&id) {
            return None;
        }
        Some(
            self.preload_slots
                .get(&id)
                .map_or(PreloadState::Idle, |slot| slot.state),
        )
    }

    pub fn begin_preload(&mut self, id: u64) -> Result<PreloadState, TransitionError> {
        let memory_bytes = self
            .entries
            .get(&id)
            .ok_or(TransitionError::EntryNotFound { id })?
            .memory_bytes;

        if let Some(slot) = self.preload_slots.get(&id) {
            if matches!(slot.state, PreloadState::Faulted) {
                let next = PreloadState::Preloading { progress_pct: 0 };
                self.preload_slots.insert(
                    id,
                    PreloadSlot {
                        state: next,
                        reserved_bytes: memory_bytes,
                    },
                );
                return Ok(next);
            }
            return Err(TransitionError::InvalidStateTransition);
        }

        if self.preload_slots.len() >= MAX_PRELOAD_SLOTS {
            return Err(TransitionError::PreloadSlotLimitExceeded);
        }
        let projected = self
            .used_memory_bytes()
            .checked_add(memory_bytes)
            .ok_or(TransitionError::MemoryBudgetExceeded)?;
        if projected > self.memory_budget_bytes {
            return Err(TransitionError::MemoryBudgetExceeded);
        }

        let next = PreloadState::Preloading { progress_pct: 0 };
        self.preload_slots.insert(
            id,
            PreloadSlot {
                state: next,
                reserved_bytes: memory_bytes,
            },
        );
        Ok(next)
    }

    pub fn update_preload_progress(
        &mut self,
        id: u64,
        progress_pct: u8,
    ) -> Result<PreloadState, TransitionError> {
        if progress_pct > 100 {
            return Err(TransitionError::InvalidProgress);
        }
        if !self.entries.contains_key(&id) {
            return Err(TransitionError::EntryNotFound { id });
        }
        let slot = self
            .preload_slots
            .get_mut(&id)
            .ok_or(TransitionError::InvalidStateTransition)?;
        if !matches!(slot.state, PreloadState::Preloading { .. }) {
            return Err(TransitionError::InvalidStateTransition);
        }
        let next = if progress_pct == 100 {
            PreloadState::Ready
        } else {
            PreloadState::Preloading { progress_pct }
        };
        slot.state = next;
        Ok(next)
    }

    pub fn mark_preload_ready(&mut self, id: u64) -> Result<PreloadState, TransitionError> {
        self.update_preload_progress(id, 100)
    }

    pub fn mark_preload_faulted(&mut self, id: u64) -> Result<PreloadState, TransitionError> {
        if !self.entries.contains_key(&id) {
            return Err(TransitionError::EntryNotFound { id });
        }
        let slot = self
            .preload_slots
            .get_mut(&id)
            .ok_or(TransitionError::InvalidStateTransition)?;
        if matches!(
            slot.state,
            PreloadState::Active | PreloadState::TailDraining { .. }
        ) {
            return Err(TransitionError::InvalidStateTransition);
        }
        slot.state = PreloadState::Faulted;
        Ok(slot.state)
    }

    pub fn release_slot(&mut self, id: u64) -> Result<(), TransitionError> {
        if !self.entries.contains_key(&id) {
            return Err(TransitionError::EntryNotFound { id });
        }
        if self.active_entry_id == Some(id) {
            return Err(TransitionError::InvalidStateTransition);
        }
        self.preload_slots.remove(&id);
        Ok(())
    }

    pub fn plan_transition(
        &self,
        target_id: u64,
        current_beat: f64,
        hold_ms: u64,
        force_override: bool,
    ) -> Result<TransitionPlan, TransitionError> {
        if self.entries.is_empty() {
            return Err(TransitionError::EmptySetlist);
        }
        let target_entry = self
            .entries
            .get(&target_id)
            .ok_or(TransitionError::EntryNotFound { id: target_id })?;
        if self.active_entry_id == Some(target_id) {
            return Err(TransitionError::SameTargetEntry { id: target_id });
        }
        self.safety_lock.authorize_switch(hold_ms, force_override)?;

        let target_slot = self
            .preload_slots
            .get(&target_id)
            .ok_or(TransitionError::EntryNotPreloaded { id: target_id })?;
        if !matches!(target_slot.state, PreloadState::Ready) {
            return Err(TransitionError::EntryNotPreloaded { id: target_id });
        }

        let (grid, tempo_bpm, beats_per_bar, tail_drain) = match self.active_entry_id {
            Some(active_id) => {
                let active_entry = self
                    .entries
                    .get(&active_id)
                    .ok_or(TransitionError::EntryNotFound { id: active_id })?;
                let drain = self.tail_policy.compute_drain_plan(active_entry)?;
                (
                    target_entry.quantize_grid,
                    active_entry.tempo_bpm,
                    active_entry.beats_per_bar,
                    Some(drain),
                )
            }
            None => (
                target_entry.quantize_grid,
                target_entry.tempo_bpm,
                target_entry.beats_per_bar,
                None,
            ),
        };

        let trigger = compute_quantized_trigger(
            current_beat,
            tempo_bpm,
            beats_per_bar,
            self.sample_rate_hz,
            grid,
        )?;

        Ok(TransitionPlan {
            from_entry_id: self.active_entry_id,
            to_entry_id: target_id,
            trigger,
            tail_drain,
        })
    }

    pub fn commit_transition(
        &mut self,
        target_id: u64,
        current_beat: f64,
        hold_ms: u64,
        force_override: bool,
    ) -> Result<TransitionPlan, TransitionError> {
        let plan = self.plan_transition(target_id, current_beat, hold_ms, force_override)?;
        if let (Some(from_id), Some(drain)) = (plan.from_entry_id, plan.tail_drain)
            && let Some(slot) = self.preload_slots.get_mut(&from_id)
        {
            if drain.release_after_ms == 0 {
                self.preload_slots.remove(&from_id);
            } else {
                slot.state = PreloadState::TailDraining {
                    remaining_ms: drain.release_after_ms,
                };
            }
        }
        if let Some(slot) = self.preload_slots.get_mut(&target_id) {
            slot.state = PreloadState::Active;
        }
        self.active_entry_id = Some(target_id);
        Ok(plan)
    }

    pub fn tick_draining_tails(&mut self, elapsed_ms: u64) -> Vec<u64> {
        let mut released = Vec::new();
        for (&id, slot) in &mut self.preload_slots {
            if let PreloadState::TailDraining { remaining_ms } = slot.state {
                let next_remaining = remaining_ms.saturating_sub(elapsed_ms);
                if next_remaining == 0 {
                    released.push(id);
                } else {
                    slot.state = PreloadState::TailDraining {
                        remaining_ms: next_remaining,
                    };
                }
            }
        }
        for id in &released {
            self.preload_slots.remove(id);
        }
        released
    }
}
