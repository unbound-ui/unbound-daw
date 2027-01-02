use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchQuantization {
    None,
    Eighth,
    Quarter,
    Half,
    Bar,
    TwoBars,
    FourBars,
    EightBars,
    CustomTicks(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowActionKind {
    None,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    Any,
    Other,
    JumpToSlot(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipPlaybackState {
    Empty,
    Stopped,
    QueuedLaunch,
    Playing,
    QueuedStop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LegatoMode {
    Off,
    PreservePhase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpecError {
    EmptyTrackId,
    EmptyClipId,
    InvalidBpm,
    InvalidTimeSignature,
    InvalidPpq,
    InvalidSampleRate,
    InvalidQuantizationTicks,
    InvalidFollowActionChance,
    InvalidFollowActionDelay,
    InvalidVelocitySensitivity,
    InvalidQueueCapacity,
    TrackAlreadyExists(String),
    TrackNotFound(String),
    ClipNotFound(String, usize),
    SlotOutOfRange(usize),
    NoEligibleFollowTarget(usize),
    QueueCapacityExceeded(usize),
    ArithmeticOverflow,
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTrackId => write!(f, "轨道标识不能为空"),
            Self::EmptyClipId => write!(f, "片段标识不能为空"),
            Self::InvalidBpm => write!(f, "速度 BPM 必须为有限正数且处于 20.0 至 400.0 之间"),
            Self::InvalidTimeSignature => write!(f, "拍号无效：分子须大于 0 且分母须为 2 的幂次"),
            Self::InvalidPpq => write!(f, "每拍脉冲数 PPQ 须处于 24 至 9600 之间"),
            Self::InvalidSampleRate => write!(f, "采样率须大于 0"),
            Self::InvalidQuantizationTicks => write!(f, "自定义量化步长必须大于 0"),
            Self::InvalidFollowActionChance => write!(f, "跟随动作主分支概率必须在 0 至 100 之间"),
            Self::InvalidFollowActionDelay => write!(f, "跟随动作延时不能全为 0"),
            Self::InvalidVelocitySensitivity => write!(f, "力度灵敏度必须在 0 至 100 之间"),
            Self::InvalidQueueCapacity => write!(f, "队列容量上限必须大于 0"),
            Self::TrackAlreadyExists(id) => write!(f, "轨道已存在：{}", id),
            Self::TrackNotFound(id) => write!(f, "未找到指定轨道：{}", id),
            Self::ClipNotFound(id, slot) => write!(f, "轨道 {} 的槽位 {} 不存在片段", id, slot),
            Self::SlotOutOfRange(slot) => write!(f, "跟随动作目标槽位超出范围：{}", slot),
            Self::NoEligibleFollowTarget(slot) => {
                write!(f, "槽位 {} 找不到可执行的跟随动作目标", slot)
            }
            Self::QueueCapacityExceeded(limit) => write!(f, "排队事件数量超过上限：{}", limit),
            Self::ArithmeticOverflow => write!(f, "时间刻度换算发生整数溢出"),
        }
    }
}

impl Error for SpecError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MusicalGrid {
    bpm: f64,
    numerator: u8,
    denominator: u8,
    ppq: u32,
}

impl MusicalGrid {
    pub fn new(bpm: f64, numerator: u8, denominator: u8, ppq: u32) -> Result<Self, SpecError> {
        if !bpm.is_finite() || !(20.0..=400.0).contains(&bpm) {
            return Err(SpecError::InvalidBpm);
        }
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || !valid_denom {
            return Err(SpecError::InvalidTimeSignature);
        }
        if !(24..=9600).contains(&ppq) {
            return Err(SpecError::InvalidPpq);
        }
        Ok(Self {
            bpm,
            numerator,
            denominator,
            ppq,
        })
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn numerator(&self) -> u8 {
        self.numerator
    }

    pub fn denominator(&self) -> u8 {
        self.denominator
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn ticks_per_beat(&self) -> u64 {
        let base = u64::from(self.ppq) * 4;
        base / u64::from(self.denominator)
    }

    pub fn ticks_per_bar(&self) -> u64 {
        self.ticks_per_beat() * u64::from(self.numerator)
    }

    pub fn quantization_ticks(&self, quantization: LaunchQuantization) -> Result<u64, SpecError> {
        let ticks = match quantization {
            LaunchQuantization::None => 0,
            LaunchQuantization::Eighth => u64::from(self.ppq) / 2,
            LaunchQuantization::Quarter => u64::from(self.ppq),
            LaunchQuantization::Half => u64::from(self.ppq) * 2,
            LaunchQuantization::Bar => self.ticks_per_bar(),
            LaunchQuantization::TwoBars => self
                .ticks_per_bar()
                .checked_mul(2)
                .ok_or(SpecError::ArithmeticOverflow)?,
            LaunchQuantization::FourBars => self
                .ticks_per_bar()
                .checked_mul(4)
                .ok_or(SpecError::ArithmeticOverflow)?,
            LaunchQuantization::EightBars => self
                .ticks_per_bar()
                .checked_mul(8)
                .ok_or(SpecError::ArithmeticOverflow)?,
            LaunchQuantization::CustomTicks(val) => {
                if val == 0 {
                    return Err(SpecError::InvalidQuantizationTicks);
                }
                val
            }
        };
        Ok(ticks)
    }

    pub fn next_quantized_tick(
        &self,
        current_tick: u64,
        quantization: LaunchQuantization,
    ) -> Result<u64, SpecError> {
        let step = self.quantization_ticks(quantization)?;
        if step == 0 {
            return Ok(current_tick);
        }
        let remainder = current_tick % step;
        if remainder == 0 {
            Ok(current_tick)
        } else {
            current_tick
                .checked_add(step - remainder)
                .ok_or(SpecError::ArithmeticOverflow)
        }
    }

    pub fn ticks_to_samples(&self, ticks: u64, sample_rate: u32) -> Result<u64, SpecError> {
        if sample_rate == 0 {
            return Err(SpecError::InvalidSampleRate);
        }
        let quarter_notes = (ticks as f64) / (self.ppq as f64);
        let seconds = quarter_notes * (60.0 / self.bpm);
        let samples = (seconds * (sample_rate as f64)).round();
        if !samples.is_finite() || samples < 0.0 || samples > (u64::MAX as f64) {
            return Err(SpecError::ArithmeticOverflow);
        }
        Ok(samples as u64)
    }

    pub fn samples_to_ticks(&self, samples: u64, sample_rate: u32) -> Result<u64, SpecError> {
        if sample_rate == 0 {
            return Err(SpecError::InvalidSampleRate);
        }
        let seconds = (samples as f64) / (sample_rate as f64);
        let quarter_notes = seconds * (self.bpm / 60.0);
        let ticks = (quarter_notes * (self.ppq as f64)).round();
        if !ticks.is_finite() || ticks < 0.0 || ticks > (u64::MAX as f64) {
            return Err(SpecError::ArithmeticOverflow);
        }
        Ok(ticks as u64)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FollowActionRule {
    pub delay_beats: u32,
    pub delay_sub_ticks: u64,
    pub primary: FollowActionKind,
    pub secondary: FollowActionKind,
    pub primary_chance_percent: u8,
    pub enabled: bool,
}

impl FollowActionRule {
    pub fn disabled() -> Self {
        Self {
            delay_beats: 1,
            delay_sub_ticks: 0,
            primary: FollowActionKind::None,
            secondary: FollowActionKind::None,
            primary_chance_percent: 100,
            enabled: false,
        }
    }

    pub fn new(
        delay_beats: u32,
        delay_sub_ticks: u64,
        primary: FollowActionKind,
        secondary: FollowActionKind,
        primary_chance_percent: u8,
        enabled: bool,
    ) -> Result<Self, SpecError> {
        let rule = Self {
            delay_beats,
            delay_sub_ticks,
            primary,
            secondary,
            primary_chance_percent,
            enabled,
        };
        rule.validate()?;
        Ok(rule)
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if self.primary_chance_percent > 100 {
            return Err(SpecError::InvalidFollowActionChance);
        }
        if self.enabled && self.delay_beats == 0 && self.delay_sub_ticks == 0 {
            return Err(SpecError::InvalidFollowActionDelay);
        }
        Ok(())
    }

    pub fn total_delay_ticks(&self, grid: &MusicalGrid) -> Result<u64, SpecError> {
        let beat_part = u64::from(self.delay_beats)
            .checked_mul(grid.ticks_per_beat())
            .ok_or(SpecError::ArithmeticOverflow)?;
        beat_part
            .checked_add(self.delay_sub_ticks)
            .ok_or(SpecError::ArithmeticOverflow)
    }

    pub fn select_action(&self, roll_percent: u8) -> Result<FollowActionKind, SpecError> {
        if !self.enabled {
            return Ok(FollowActionKind::None);
        }
        let clamped = roll_percent.min(100);
        if clamped < self.primary_chance_percent {
            Ok(self.primary)
        } else {
            Ok(self.secondary)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipLaunchSpec {
    pub clip_id: String,
    pub slot_index: usize,
    pub launch_mode: LaunchMode,
    pub quantization: LaunchQuantization,
    pub legato: LegatoMode,
    pub loop_length_ticks: u64,
    pub velocity_sensitivity_percent: u8,
    pub follow_action: FollowActionRule,
}

impl ClipLaunchSpec {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        clip_id: impl Into<String>,
        slot_index: usize,
        launch_mode: LaunchMode,
        quantization: LaunchQuantization,
        legato: LegatoMode,
        loop_length_ticks: u64,
        velocity_sensitivity_percent: u8,
        follow_action: FollowActionRule,
    ) -> Result<Self, SpecError> {
        let spec = Self {
            clip_id: clip_id.into(),
            slot_index,
            launch_mode,
            quantization,
            legato,
            loop_length_ticks,
            velocity_sensitivity_percent,
            follow_action,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if self.clip_id.trim().is_empty() {
            return Err(SpecError::EmptyClipId);
        }
        if self.velocity_sensitivity_percent > 100 {
            return Err(SpecError::InvalidVelocitySensitivity);
        }
        self.follow_action.validate()?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueuedLaunchEvent {
    pub event_id: u64,
    pub track_id: String,
    pub target_slot: usize,
    pub trigger_tick: u64,
    pub scheduled_tick: u64,
    pub start_phase_ticks: u64,
    pub is_stop_command: bool,
    pub from_follow_action: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrackLaunchLane {
    track_id: String,
    active_slot: Option<usize>,
    active_start_tick: u64,
    slots: BTreeMap<usize, ClipLaunchSpec>,
    states: BTreeMap<usize, ClipPlaybackState>,
    pending_event_id: Option<u64>,
}

impl TrackLaunchLane {
    pub fn new(track_id: impl Into<String>) -> Result<Self, SpecError> {
        let id = track_id.into();
        if id.trim().is_empty() {
            return Err(SpecError::EmptyTrackId);
        }
        Ok(Self {
            track_id: id,
            active_slot: None,
            active_start_tick: 0,
            slots: BTreeMap::new(),
            states: BTreeMap::new(),
            pending_event_id: None,
        })
    }

    pub fn track_id(&self) -> &str {
        &self.track_id
    }

    pub fn active_slot(&self) -> Option<usize> {
        self.active_slot
    }

    pub fn register_clip(&mut self, spec: ClipLaunchSpec) -> Result<(), SpecError> {
        spec.validate()?;
        let slot = spec.slot_index;
        self.slots.insert(slot, spec);
        self.states
            .entry(slot)
            .or_insert(ClipPlaybackState::Stopped);
        Ok(())
    }

    pub fn slot_state(&self, slot_index: usize) -> ClipPlaybackState {
        self.states
            .get(&slot_index)
            .copied()
            .unwrap_or(ClipPlaybackState::Empty)
    }

    pub fn compute_legato_phase(&self, spec: &ClipLaunchSpec, scheduled_tick: u64) -> u64 {
        match spec.legato {
            LegatoMode::Off => 0,
            LegatoMode::PreservePhase => {
                if self.active_slot.is_none() || spec.loop_length_ticks == 0 {
                    0
                } else {
                    scheduled_tick.saturating_sub(self.active_start_tick) % spec.loop_length_ticks
                }
            }
        }
    }

    pub fn resolve_follow_target(
        &self,
        current_slot: usize,
        kind: FollowActionKind,
        selector_seed: u64,
    ) -> Result<Option<usize>, SpecError> {
        let keys: Vec<usize> = self.slots.keys().copied().collect();
        if keys.is_empty() {
            return Err(SpecError::NoEligibleFollowTarget(current_slot));
        }
        match kind {
            FollowActionKind::None | FollowActionKind::Stop => Ok(None),
            FollowActionKind::PlayAgain => Ok(Some(current_slot)),
            FollowActionKind::First => Ok(keys.first().copied()),
            FollowActionKind::Last => Ok(keys.last().copied()),
            FollowActionKind::Next => {
                let pos = keys.iter().position(|&k| k == current_slot);
                match pos {
                    Some(idx) if idx + 1 < keys.len() => Ok(Some(keys[idx + 1])),
                    Some(_) => Ok(keys.first().copied()),
                    None => Ok(keys.first().copied()),
                }
            }
            FollowActionKind::Previous => {
                let pos = keys.iter().position(|&k| k == current_slot);
                match pos {
                    Some(idx) if idx > 0 => Ok(Some(keys[idx - 1])),
                    Some(_) => Ok(keys.last().copied()),
                    None => Ok(keys.last().copied()),
                }
            }
            FollowActionKind::Any => {
                let idx = (selector_seed as usize) % keys.len();
                Ok(Some(keys[idx]))
            }
            FollowActionKind::Other => {
                let others: Vec<usize> = keys.into_iter().filter(|&k| k != current_slot).collect();
                if others.is_empty() {
                    return Err(SpecError::NoEligibleFollowTarget(current_slot));
                }
                let idx = (selector_seed as usize) % others.len();
                Ok(Some(others[idx]))
            }
            FollowActionKind::JumpToSlot(target) => {
                if self.slots.contains_key(&target) {
                    Ok(Some(target))
                } else {
                    Err(SpecError::SlotOutOfRange(target))
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct LaunchQueueEngine {
    grid: MusicalGrid,
    lanes: BTreeMap<String, TrackLaunchLane>,
    queue: BTreeMap<u64, QueuedLaunchEvent>,
    next_event_id: u64,
    max_queue_size: usize,
    executed_history: Vec<QueuedLaunchEvent>,
    cancelled_events: BTreeSet<u64>,
}

impl LaunchQueueEngine {
    pub fn new(grid: MusicalGrid, max_queue_size: usize) -> Result<Self, SpecError> {
        if max_queue_size == 0 {
            return Err(SpecError::InvalidQueueCapacity);
        }
        Ok(Self {
            grid,
            lanes: BTreeMap::new(),
            queue: BTreeMap::new(),
            next_event_id: 1,
            max_queue_size,
            executed_history: Vec::new(),
            cancelled_events: BTreeSet::new(),
        })
    }

    pub fn grid(&self) -> MusicalGrid {
        self.grid
    }

    pub fn add_track(&mut self, track_id: impl Into<String>) -> Result<(), SpecError> {
        let lane = TrackLaunchLane::new(track_id)?;
        let key = lane.track_id().to_string();
        if self.lanes.contains_key(&key) {
            return Err(SpecError::TrackAlreadyExists(key));
        }
        self.lanes.insert(key, lane);
        Ok(())
    }

    pub fn register_clip(&mut self, track_id: &str, spec: ClipLaunchSpec) -> Result<(), SpecError> {
        let lane = self
            .lanes
            .get_mut(track_id)
            .ok_or_else(|| SpecError::TrackNotFound(track_id.to_string()))?;
        lane.register_clip(spec)
    }

    pub fn pending_count(&self) -> usize {
        self.queue.len()
    }

    pub fn cancelled_count(&self) -> usize {
        self.cancelled_events.len()
    }

    pub fn executed_history(&self) -> &[QueuedLaunchEvent] {
        &self.executed_history
    }

    pub fn active_slot(&self, track_id: &str) -> Result<Option<usize>, SpecError> {
        let lane = self
            .lanes
            .get(track_id)
            .ok_or_else(|| SpecError::TrackNotFound(track_id.to_string()))?;
        Ok(lane.active_slot())
    }

    pub fn track_state(
        &self,
        track_id: &str,
        slot_index: usize,
    ) -> Result<ClipPlaybackState, SpecError> {
        let lane = self
            .lanes
            .get(track_id)
            .ok_or_else(|| SpecError::TrackNotFound(track_id.to_string()))?;
        Ok(lane.slot_state(slot_index))
    }

    pub fn queued_events_ordered(&self) -> Vec<QueuedLaunchEvent> {
        let mut events: Vec<QueuedLaunchEvent> = self.queue.values().cloned().collect();
        events.sort_by_key(|ev| (ev.scheduled_tick, ev.event_id));
        events
    }

    fn cancel_pending_for_track(&mut self, track_id: &str) {
        if let Some(lane) = self.lanes.get_mut(track_id)
            && let Some(prev_id) = lane.pending_event_id.take()
            && let Some(removed) = self.queue.remove(&prev_id)
        {
            self.cancelled_events.insert(prev_id);
            if lane.active_slot == Some(removed.target_slot) {
                lane.states
                    .insert(removed.target_slot, ClipPlaybackState::Playing);
            } else if lane.slots.contains_key(&removed.target_slot) {
                lane.states
                    .insert(removed.target_slot, ClipPlaybackState::Stopped);
            }
        }
    }

    pub fn trigger_clip(
        &mut self,
        track_id: &str,
        slot_index: usize,
        current_tick: u64,
    ) -> Result<QueuedLaunchEvent, SpecError> {
        let (launch_mode, quantization, active_slot, phase_spec) = {
            let lane = self
                .lanes
                .get(track_id)
                .ok_or_else(|| SpecError::TrackNotFound(track_id.to_string()))?;
            let spec = lane
                .slots
                .get(&slot_index)
                .ok_or_else(|| SpecError::ClipNotFound(track_id.to_string(), slot_index))?;
            (
                spec.launch_mode,
                spec.quantization,
                lane.active_slot,
                spec.clone(),
            )
        };

        let is_stop_command = launch_mode == LaunchMode::Toggle && active_slot == Some(slot_index);
        let scheduled_tick = self.grid.next_quantized_tick(current_tick, quantization)?;

        self.cancel_pending_for_track(track_id);

        if self.queue.len() >= self.max_queue_size {
            return Err(SpecError::QueueCapacityExceeded(self.max_queue_size));
        }

        let start_phase_ticks = {
            let lane = self
                .lanes
                .get(track_id)
                .ok_or_else(|| SpecError::TrackNotFound(track_id.to_string()))?;
            if is_stop_command {
                0
            } else {
                lane.compute_legato_phase(&phase_spec, scheduled_tick)
            }
        };

        let event_id = self.next_event_id;
        self.next_event_id = self
            .next_event_id
            .checked_add(1)
            .ok_or(SpecError::ArithmeticOverflow)?;

        let event = QueuedLaunchEvent {
            event_id,
            track_id: track_id.to_string(),
            target_slot: slot_index,
            trigger_tick: current_tick,
            scheduled_tick,
            start_phase_ticks,
            is_stop_command,
            from_follow_action: false,
        };

        if let Some(lane) = self.lanes.get_mut(track_id) {
            lane.pending_event_id = Some(event_id);
            let next_state = if is_stop_command {
                ClipPlaybackState::QueuedStop
            } else {
                ClipPlaybackState::QueuedLaunch
            };
            lane.states.insert(slot_index, next_state);
        }

        self.queue.insert(event_id, event.clone());
        Ok(event)
    }

    pub fn release_gate(
        &mut self,
        track_id: &str,
        slot_index: usize,
        current_tick: u64,
    ) -> Result<Option<QueuedLaunchEvent>, SpecError> {
        let (launch_mode, quantization, active_slot) = {
            let lane = self
                .lanes
                .get(track_id)
                .ok_or_else(|| SpecError::TrackNotFound(track_id.to_string()))?;
            let spec = lane
                .slots
                .get(&slot_index)
                .ok_or_else(|| SpecError::ClipNotFound(track_id.to_string(), slot_index))?;
            (spec.launch_mode, spec.quantization, lane.active_slot)
        };

        if launch_mode != LaunchMode::Gate || active_slot != Some(slot_index) {
            return Ok(None);
        }

        let event = self.stop_track(track_id, quantization, current_tick)?;
        Ok(Some(event))
    }

    pub fn stop_track(
        &mut self,
        track_id: &str,
        quantization: LaunchQuantization,
        current_tick: u64,
    ) -> Result<QueuedLaunchEvent, SpecError> {
        let target_slot = {
            let lane = self
                .lanes
                .get(track_id)
                .ok_or_else(|| SpecError::TrackNotFound(track_id.to_string()))?;
            lane.active_slot.unwrap_or(0)
        };

        let scheduled_tick = self.grid.next_quantized_tick(current_tick, quantization)?;
        self.cancel_pending_for_track(track_id);

        if self.queue.len() >= self.max_queue_size {
            return Err(SpecError::QueueCapacityExceeded(self.max_queue_size));
        }

        let event_id = self.next_event_id;
        self.next_event_id = self
            .next_event_id
            .checked_add(1)
            .ok_or(SpecError::ArithmeticOverflow)?;

        let event = QueuedLaunchEvent {
            event_id,
            track_id: track_id.to_string(),
            target_slot,
            trigger_tick: current_tick,
            scheduled_tick,
            start_phase_ticks: 0,
            is_stop_command: true,
            from_follow_action: false,
        };

        if let Some(lane) = self.lanes.get_mut(track_id) {
            lane.pending_event_id = Some(event_id);
            if lane.slots.contains_key(&target_slot) {
                lane.states
                    .insert(target_slot, ClipPlaybackState::QueuedStop);
            }
        }

        self.queue.insert(event_id, event.clone());
        Ok(event)
    }

    pub fn advance_to_tick(
        &mut self,
        target_tick: u64,
        roll_percent: u8,
        selector_seed: u64,
    ) -> Result<Vec<QueuedLaunchEvent>, SpecError> {
        let mut fired_events = Vec::new();
        loop {
            let next_due = self
                .queue
                .values()
                .filter(|ev| ev.scheduled_tick <= target_tick)
                .min_by_key(|ev| (ev.scheduled_tick, ev.event_id))
                .map(|ev| ev.event_id);

            let Some(event_id) = next_due else {
                break;
            };
            let Some(event) = self.queue.remove(&event_id) else {
                break;
            };

            let follow_schedule = {
                let Some(lane) = self.lanes.get_mut(&event.track_id) else {
                    continue;
                };
                if lane.pending_event_id == Some(event_id) {
                    lane.pending_event_id = None;
                }
                if event.is_stop_command {
                    if let Some(prev) = lane.active_slot.take() {
                        lane.states.insert(prev, ClipPlaybackState::Stopped);
                    }
                    if lane.slots.contains_key(&event.target_slot) {
                        lane.states
                            .insert(event.target_slot, ClipPlaybackState::Stopped);
                    }
                    None
                } else {
                    if let Some(prev) = lane.active_slot
                        && prev != event.target_slot
                    {
                        lane.states.insert(prev, ClipPlaybackState::Stopped);
                    }
                    lane.active_slot = Some(event.target_slot);
                    lane.active_start_tick = event.scheduled_tick;
                    lane.states
                        .insert(event.target_slot, ClipPlaybackState::Playing);

                    lane.slots
                        .get(&event.target_slot)
                        .cloned()
                        .and_then(|spec| {
                            if spec.follow_action.enabled {
                                Some((spec.follow_action, event.target_slot, event.scheduled_tick))
                            } else {
                                None
                            }
                        })
                }
            };

            self.executed_history.push(event.clone());
            fired_events.push(event.clone());

            if let Some((rule, current_slot, base_tick)) = follow_schedule {
                let action = rule.select_action(roll_percent)?;
                if action != FollowActionKind::None {
                    let delay = rule.total_delay_ticks(&self.grid)?;
                    let follow_tick = base_tick
                        .checked_add(delay)
                        .ok_or(SpecError::ArithmeticOverflow)?;
                    if self.queue.len() >= self.max_queue_size {
                        return Err(SpecError::QueueCapacityExceeded(self.max_queue_size));
                    }
                    let (target_opt, is_stop) = {
                        let lane = self
                            .lanes
                            .get(&event.track_id)
                            .ok_or_else(|| SpecError::TrackNotFound(event.track_id.clone()))?;
                        if action == FollowActionKind::Stop {
                            (Some(current_slot), true)
                        } else {
                            (
                                lane.resolve_follow_target(current_slot, action, selector_seed)?,
                                false,
                            )
                        }
                    };
                    if let Some(next_slot) = target_opt {
                        let follow_id = self.next_event_id;
                        self.next_event_id = self
                            .next_event_id
                            .checked_add(1)
                            .ok_or(SpecError::ArithmeticOverflow)?;
                        let follow_event = QueuedLaunchEvent {
                            event_id: follow_id,
                            track_id: event.track_id.clone(),
                            target_slot: next_slot,
                            trigger_tick: base_tick,
                            scheduled_tick: follow_tick,
                            start_phase_ticks: 0,
                            is_stop_command: is_stop,
                            from_follow_action: true,
                        };
                        if let Some(lane) = self.lanes.get_mut(&event.track_id) {
                            lane.pending_event_id = Some(follow_id);
                        }
                        self.queue.insert(follow_id, follow_event);
                    }
                }
            }
        }
        Ok(fired_events)
    }
}

#[cfg(test)]
mod tests;
