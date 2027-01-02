use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LooperError {
    InvalidConfig(String),
    InvalidTransition {
        from: LooperState,
        event: PedalEvent,
    },
    TrackNotFound(u16),
    DuplicateTrack(u16),
    UndoStackEmpty,
    RedoStackEmpty,
    LayerLimitExceeded {
        track_id: u16,
        max_layers: usize,
    },
    MultiplierOutOfRange {
        multiplier: u32,
        max_multiplier: u32,
    },
    TempoOutOfRange {
        bpm_millies: u32,
    },
    EmptyBaseLoop,
    BackwardClock {
        current_tick: u64,
        target_tick: u64,
    },
    PendingActionConflict {
        track_id: u16,
    },
}

impl fmt::Display for LooperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "循环录音机配置无效：{}", msg),
            Self::InvalidTransition { from, event } => {
                write!(f, "状态 {:?} 不接受踩踏事件 {:?}", from, event)
            }
            Self::TrackNotFound(id) => write!(f, "未找到编号为 {} 的循环音轨", id),
            Self::DuplicateTrack(id) => write!(f, "循环音轨编号 {} 已存在", id),
            Self::UndoStackEmpty => write!(f, "撤销栈为空，无法继续撤销叠录层"),
            Self::RedoStackEmpty => write!(f, "重做栈为空，无法继续重做叠录层"),
            Self::LayerLimitExceeded {
                track_id,
                max_layers,
            } => write!(f, "音轨 {} 叠录层数已达上限 {}", track_id, max_layers),
            Self::MultiplierOutOfRange {
                multiplier,
                max_multiplier,
            } => write!(
                f,
                "倍增系数 {} 超出允许范围 1..={}",
                multiplier, max_multiplier
            ),
            Self::TempoOutOfRange { bpm_millies } => {
                write!(
                    f,
                    "速度参数 {} 毫拍每分钟超出有效范围 20000..=400000",
                    bpm_millies
                )
            }
            Self::EmptyBaseLoop => write!(f, "基础循环为空，无法执行播放、叠录或倍增操作"),
            Self::BackwardClock {
                current_tick,
                target_tick,
            } => write!(
                f,
                "时钟不能回退：当前 {}，目标 {}",
                current_tick, target_tick
            ),
            Self::PendingActionConflict { track_id } => {
                write!(f, "音轨 {} 已存在待执行的量化切换动作", track_id)
            }
        }
    }
}

impl std::error::Error for LooperError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MeterSignature {
    pub beats_per_bar: u8,
    pub beat_unit: u8,
}

impl Default for MeterSignature {
    fn default() -> Self {
        Self {
            beats_per_bar: 4,
            beat_unit: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantizeGrid {
    Immediate,
    Beat,
    Bar,
    Bars(u32),
    Cycle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LoopTimePosition {
    pub bar: u64,
    pub beat: u32,
    pub tick: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlaybackRate {
    Full,
    Half,
}

impl PlaybackRate {
    pub fn toggled(self) -> Self {
        match self {
            Self::Full => Self::Half,
            Self::Half => Self::Full,
        }
    }

    pub fn duration_multiplier(self) -> u64 {
        match self {
            Self::Full => 1,
            Self::Half => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlaybackDirection {
    Forward,
    Reverse,
}

impl PlaybackDirection {
    pub fn toggled(self) -> Self {
        match self {
            Self::Forward => Self::Reverse,
            Self::Reverse => Self::Forward,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalMode {
    SingleButton,
    MultiButton,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SingleButtonGesture {
    Tap,
    DoubleTap,
    LongPress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MultiButtonPedal {
    RecPlayOverdub,
    StopClear,
    UndoRedo,
    HalfSpeed,
    Reverse,
    Multiply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalEvent {
    Single(SingleButtonGesture),
    Multi(MultiButtonPedal),
    ForceStop,
    ForceClear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LooperState {
    Empty,
    Armed,
    Recording,
    Playing,
    Overdubbing,
    Stopped,
    Multiplying,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransitionAction {
    StartBaseRecord,
    CloseBaseRecordAndPlay,
    StartOverdub,
    CommitOverdubAndPlay,
    UndoLastLayer,
    RedoLastLayer,
    EnterMultiply,
    CommitMultiplyAndPlay,
    StopPlayback,
    ResumePlayback,
    ClearTrack,
    ToggleHalfSpeed,
    ToggleReverse,
    NoOp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingTransition {
    pub target_state: LooperState,
    pub action: TransitionAction,
    pub trigger_tick: u64,
    pub source_event: PedalEvent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverdubLayer {
    pub layer_id: u64,
    pub start_tick: u64,
    pub length_ticks: u64,
    pub gain_millies: u32,
    pub reverse_recorded: bool,
    pub half_speed_recorded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionRecord {
    pub seq: u64,
    pub track_id: u16,
    pub tick: u64,
    pub from: LooperState,
    pub to: LooperState,
    pub action: TransitionAction,
    pub quantized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackSnapshot {
    pub track_id: u16,
    pub state: LooperState,
    pub base_length_ticks: u64,
    pub current_length_ticks: u64,
    pub multiplier: u32,
    pub playback_rate: PlaybackRate,
    pub direction: PlaybackDirection,
    pub active_layer_count: usize,
    pub redo_layer_count: usize,
    pub playhead_ticks: u64,
    pub sync_to_master: bool,
    pub pending_transition: Option<PendingTransition>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooperConfig {
    pub bpm_millies: u32,
    pub ppq: u32,
    pub meter: MeterSignature,
    pub pedal_mode: PedalMode,
    pub quantize: QuantizeGrid,
    pub max_layers_per_track: usize,
    pub max_multiplier: u32,
    pub single_button_overdub_first: bool,
    pub auto_sync_slaves_on_master_close: bool,
}

impl Default for LooperConfig {
    fn default() -> Self {
        Self {
            bpm_millies: 120_000,
            ppq: 960,
            meter: MeterSignature::default(),
            pedal_mode: PedalMode::SingleButton,
            quantize: QuantizeGrid::Bar,
            max_layers_per_track: 32,
            max_multiplier: 16,
            single_button_overdub_first: false,
            auto_sync_slaves_on_master_close: true,
        }
    }
}

impl LooperConfig {
    pub fn validate(&self) -> Result<(), LooperError> {
        if !(20_000..=400_000).contains(&self.bpm_millies) {
            return Err(LooperError::TempoOutOfRange {
                bpm_millies: self.bpm_millies,
            });
        }
        if self.ppq == 0 || self.ppq > 9600 {
            return Err(LooperError::InvalidConfig(
                "每四分音符脉冲数必须在 1..=9600 范围内".to_string(),
            ));
        }
        if self.meter.beats_per_bar == 0 || self.meter.beats_per_bar > 32 {
            return Err(LooperError::InvalidConfig(
                "每小节拍数必须在 1..=32 范围内".to_string(),
            ));
        }
        if !matches!(self.meter.beat_unit, 2 | 4 | 8 | 16) {
            return Err(LooperError::InvalidConfig(
                "拍号分母仅支持 2、4、8 或 16".to_string(),
            ));
        }
        if self.max_layers_per_track == 0 {
            return Err(LooperError::InvalidConfig(
                "每轨最大叠录层数必须大于 0".to_string(),
            ));
        }
        if self.max_multiplier == 0 || self.max_multiplier > 64 {
            return Err(LooperError::InvalidConfig(
                "最大倍增系数必须在 1..=64 范围内".to_string(),
            ));
        }
        if let QuantizeGrid::Bars(n) = self.quantize {
            if n == 0 {
                return Err(LooperError::InvalidConfig(
                    "量化小节数必须大于 0".to_string(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LooperTrack {
    track_id: u16,
    state: LooperState,
    base_length_ticks: u64,
    current_length_ticks: u64,
    multiplier: u32,
    playback_rate: PlaybackRate,
    direction: PlaybackDirection,
    active_layers: Vec<OverdubLayer>,
    redo_layers: Vec<OverdubLayer>,
    pending_layer_id: Option<u64>,
    next_layer_id: u64,
    record_start_tick: u64,
    pending_transition: Option<PendingTransition>,
    playhead_ticks: u64,
    sync_to_master: bool,
}

impl LooperTrack {
    fn new(track_id: u16, sync_to_master: bool) -> Self {
        Self {
            track_id,
            state: LooperState::Empty,
            base_length_ticks: 0,
            current_length_ticks: 0,
            multiplier: 1,
            playback_rate: PlaybackRate::Full,
            direction: PlaybackDirection::Forward,
            active_layers: Vec::new(),
            redo_layers: Vec::new(),
            pending_layer_id: None,
            next_layer_id: 1,
            record_start_tick: 0,
            pending_transition: None,
            playhead_ticks: 0,
            sync_to_master,
        }
    }

    fn snapshot(&self) -> TrackSnapshot {
        TrackSnapshot {
            track_id: self.track_id,
            state: self.state,
            base_length_ticks: self.base_length_ticks,
            current_length_ticks: self.current_length_ticks,
            multiplier: self.multiplier,
            playback_rate: self.playback_rate,
            direction: self.direction,
            active_layer_count: self.active_layers.len(),
            redo_layer_count: self.redo_layers.len(),
            playhead_ticks: self.playhead_ticks,
            sync_to_master: self.sync_to_master,
            pending_transition: self.pending_transition.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct FootControllerLooperFsm {
    config: LooperConfig,
    tracks: BTreeMap<u16, LooperTrack>,
    selected_track_id: Option<u16>,
    master_track_id: Option<u16>,
    current_tick: u64,
    history: Vec<TransitionRecord>,
    next_seq: u64,
    synced_tracks: BTreeSet<u16>,
}

impl FootControllerLooperFsm {
    pub fn new(config: LooperConfig) -> Result<Self, LooperError> {
        config.validate()?;
        Ok(Self {
            config,
            tracks: BTreeMap::new(),
            selected_track_id: None,
            master_track_id: None,
            current_tick: 0,
            history: Vec::new(),
            next_seq: 1,
            synced_tracks: BTreeSet::new(),
        })
    }

    pub fn config(&self) -> &LooperConfig {
        &self.config
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn master_track_id(&self) -> Option<u16> {
        self.master_track_id
    }

    pub fn selected_track_id(&self) -> Option<u16> {
        self.selected_track_id
    }

    pub fn synced_tracks(&self) -> &BTreeSet<u16> {
        &self.synced_tracks
    }

    pub fn history(&self) -> &[TransitionRecord] {
        &self.history
    }

    pub fn create_track(&mut self, track_id: u16, sync_to_master: bool) -> Result<(), LooperError> {
        if self.tracks.contains_key(&track_id) {
            return Err(LooperError::DuplicateTrack(track_id));
        }
        self.tracks
            .insert(track_id, LooperTrack::new(track_id, sync_to_master));
        if self.selected_track_id.is_none() {
            self.selected_track_id = Some(track_id);
        }
        if sync_to_master {
            self.synced_tracks.insert(track_id);
        }
        Ok(())
    }

    pub fn select_track(&mut self, track_id: u16) -> Result<(), LooperError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(LooperError::TrackNotFound(track_id));
        }
        self.selected_track_id = Some(track_id);
        Ok(())
    }

    pub fn set_pedal_mode(&mut self, mode: PedalMode) {
        self.config.pedal_mode = mode;
    }

    pub fn set_quantize(&mut self, grid: QuantizeGrid) -> Result<(), LooperError> {
        if let QuantizeGrid::Bars(n) = grid {
            if n == 0 {
                return Err(LooperError::InvalidConfig(
                    "量化小节数必须大于 0".to_string(),
                ));
            }
        }
        self.config.quantize = grid;
        Ok(())
    }

    pub fn set_bpm_millies(&mut self, bpm_millies: u32) -> Result<(), LooperError> {
        if !(20_000..=400_000).contains(&bpm_millies) {
            return Err(LooperError::TempoOutOfRange { bpm_millies });
        }
        self.config.bpm_millies = bpm_millies;
        Ok(())
    }

    pub fn beat_ticks(&self) -> u64 {
        let ppq = u64::from(self.config.ppq);
        let beat_unit = u64::from(self.config.meter.beat_unit);
        (ppq.saturating_mul(4)) / beat_unit
    }

    pub fn bar_ticks(&self) -> u64 {
        self.beat_ticks()
            .saturating_mul(u64::from(self.config.meter.beats_per_bar))
    }

    pub fn position_at(&self, tick: u64) -> LoopTimePosition {
        let bar_len = self.bar_ticks();
        let beat_len = self.beat_ticks();
        let bar = (tick / bar_len) + 1;
        let rem_bar = tick % bar_len;
        let beat = ((rem_bar / beat_len) as u32) + 1;
        let rem_tick = (rem_bar % beat_len) as u32;
        LoopTimePosition {
            bar,
            beat,
            tick: rem_tick,
        }
    }

    pub fn next_quantized_tick(&self, track_id: u16) -> Result<u64, LooperError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(LooperError::TrackNotFound(track_id))?;
        let step = match self.config.quantize {
            QuantizeGrid::Immediate => return Ok(self.current_tick),
            QuantizeGrid::Beat => self.beat_ticks(),
            QuantizeGrid::Bar => self.bar_ticks(),
            QuantizeGrid::Bars(n) => self.bar_ticks().saturating_mul(u64::from(n)),
            QuantizeGrid::Cycle => {
                if track.current_length_ticks > 0 {
                    track.current_length_ticks
                } else {
                    self.bar_ticks()
                }
            }
        };
        let rem = self.current_tick % step;
        if rem == 0 {
            Ok(self.current_tick)
        } else {
            Ok(self.current_tick.saturating_add(step - rem))
        }
    }

    pub fn track_snapshot(&self, track_id: u16) -> Result<TrackSnapshot, LooperError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(LooperError::TrackNotFound(track_id))?;
        Ok(track.snapshot())
    }

    pub fn effective_loop_duration_ticks(&self, track_id: u16) -> Result<u64, LooperError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(LooperError::TrackNotFound(track_id))?;
        Ok(track
            .current_length_ticks
            .saturating_mul(track.playback_rate.duration_multiplier()))
    }

    pub fn handle_pedal(
        &mut self,
        track_id: u16,
        event: PedalEvent,
    ) -> Result<Option<TransitionAction>, LooperError> {
        let (state, has_pending, base_len, has_layers, has_redo) = {
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(LooperError::TrackNotFound(track_id))?;
            (
                track.state,
                track.pending_transition.is_some(),
                track.base_length_ticks,
                !track.active_layers.is_empty(),
                !track.redo_layers.is_empty(),
            )
        };

        let (action, target_state, needs_quantize) = match event {
            PedalEvent::ForceStop => match state {
                LooperState::Empty | LooperState::Stopped => (TransitionAction::NoOp, state, false),
                LooperState::Recording => (
                    TransitionAction::CloseBaseRecordAndPlay,
                    LooperState::Stopped,
                    false,
                ),
                _ => (TransitionAction::StopPlayback, LooperState::Stopped, false),
            },
            PedalEvent::ForceClear => (TransitionAction::ClearTrack, LooperState::Empty, false),
            PedalEvent::Single(gesture) => match gesture {
                SingleButtonGesture::Tap => match state {
                    LooperState::Empty | LooperState::Armed => (
                        TransitionAction::StartBaseRecord,
                        LooperState::Recording,
                        true,
                    ),
                    LooperState::Recording => {
                        if self.config.single_button_overdub_first {
                            (
                                TransitionAction::StartOverdub,
                                LooperState::Overdubbing,
                                true,
                            )
                        } else {
                            (
                                TransitionAction::CloseBaseRecordAndPlay,
                                LooperState::Playing,
                                true,
                            )
                        }
                    }
                    LooperState::Playing => (
                        TransitionAction::StartOverdub,
                        LooperState::Overdubbing,
                        true,
                    ),
                    LooperState::Overdubbing => (
                        TransitionAction::CommitOverdubAndPlay,
                        LooperState::Playing,
                        true,
                    ),
                    LooperState::Stopped => {
                        if base_len == 0 {
                            return Err(LooperError::EmptyBaseLoop);
                        }
                        (TransitionAction::ResumePlayback, LooperState::Playing, true)
                    }
                    LooperState::Multiplying => (
                        TransitionAction::CommitMultiplyAndPlay,
                        LooperState::Playing,
                        true,
                    ),
                },
                SingleButtonGesture::DoubleTap => match state {
                    LooperState::Empty | LooperState::Stopped => {
                        (TransitionAction::NoOp, state, false)
                    }
                    _ => (TransitionAction::StopPlayback, LooperState::Stopped, false),
                },
                SingleButtonGesture::LongPress => match state {
                    LooperState::Stopped => {
                        (TransitionAction::ClearTrack, LooperState::Empty, false)
                    }
                    LooperState::Playing | LooperState::Overdubbing => {
                        if has_layers {
                            (TransitionAction::UndoLastLayer, state, false)
                        } else if has_redo {
                            (TransitionAction::RedoLastLayer, state, false)
                        } else {
                            return Err(LooperError::UndoStackEmpty);
                        }
                    }
                    _ => {
                        return Err(LooperError::InvalidTransition { from: state, event });
                    }
                },
            },
            PedalEvent::Multi(pedal) => match pedal {
                MultiButtonPedal::RecPlayOverdub => match state {
                    LooperState::Empty | LooperState::Armed => (
                        TransitionAction::StartBaseRecord,
                        LooperState::Recording,
                        true,
                    ),
                    LooperState::Recording => (
                        TransitionAction::CloseBaseRecordAndPlay,
                        LooperState::Playing,
                        true,
                    ),
                    LooperState::Playing => (
                        TransitionAction::StartOverdub,
                        LooperState::Overdubbing,
                        true,
                    ),
                    LooperState::Overdubbing => (
                        TransitionAction::CommitOverdubAndPlay,
                        LooperState::Playing,
                        true,
                    ),
                    LooperState::Stopped => {
                        if base_len == 0 {
                            return Err(LooperError::EmptyBaseLoop);
                        }
                        (TransitionAction::ResumePlayback, LooperState::Playing, true)
                    }
                    LooperState::Multiplying => (
                        TransitionAction::CommitMultiplyAndPlay,
                        LooperState::Playing,
                        true,
                    ),
                },
                MultiButtonPedal::StopClear => match state {
                    LooperState::Stopped => {
                        (TransitionAction::ClearTrack, LooperState::Empty, false)
                    }
                    LooperState::Empty => (TransitionAction::NoOp, LooperState::Empty, false),
                    _ => (TransitionAction::StopPlayback, LooperState::Stopped, false),
                },
                MultiButtonPedal::UndoRedo => {
                    if has_layers {
                        (TransitionAction::UndoLastLayer, state, false)
                    } else if has_redo {
                        (TransitionAction::RedoLastLayer, state, false)
                    } else {
                        return Err(LooperError::UndoStackEmpty);
                    }
                }
                MultiButtonPedal::HalfSpeed => (TransitionAction::ToggleHalfSpeed, state, false),
                MultiButtonPedal::Reverse => (TransitionAction::ToggleReverse, state, false),
                MultiButtonPedal::Multiply => match state {
                    LooperState::Playing | LooperState::Overdubbing => (
                        TransitionAction::EnterMultiply,
                        LooperState::Multiplying,
                        true,
                    ),
                    LooperState::Multiplying => (
                        TransitionAction::CommitMultiplyAndPlay,
                        LooperState::Playing,
                        true,
                    ),
                    _ => {
                        return Err(LooperError::InvalidTransition { from: state, event });
                    }
                },
            },
        };

        if action == TransitionAction::NoOp {
            return Ok(Some(TransitionAction::NoOp));
        }

        if needs_quantize && self.config.quantize != QuantizeGrid::Immediate {
            let trigger_tick = self.next_quantized_tick(track_id)?;
            if trigger_tick > self.current_tick {
                if has_pending {
                    return Err(LooperError::PendingActionConflict { track_id });
                }
                if let Some(track) = self.tracks.get_mut(&track_id) {
                    if state == LooperState::Empty && action == TransitionAction::StartBaseRecord {
                        track.state = LooperState::Armed;
                    }
                    track.pending_transition = Some(PendingTransition {
                        target_state,
                        action,
                        trigger_tick,
                        source_event: event,
                    });
                }
                return Ok(None);
            }
        }

        let _ = self.apply_action(track_id, action, target_state, self.current_tick, false)?;
        Ok(Some(action))
    }

    pub fn advance_to(&mut self, target_tick: u64) -> Result<Vec<TransitionRecord>, LooperError> {
        if target_tick < self.current_tick {
            return Err(LooperError::BackwardClock {
                current_tick: self.current_tick,
                target_tick,
            });
        }

        let mut executed = Vec::new();
        let delta_total = target_tick - self.current_tick;
        let track_ids: Vec<u16> = self.tracks.keys().copied().collect();

        for track_id in track_ids {
            let pending = self
                .tracks
                .get(&track_id)
                .and_then(|t| t.pending_transition.clone());

            if let Some(pt) = pending {
                if pt.trigger_tick <= target_tick {
                    let pre_delta = pt.trigger_tick.saturating_sub(self.current_tick);
                    self.advance_playhead(track_id, pre_delta);
                    if let Some(track) = self.tracks.get_mut(&track_id) {
                        track.pending_transition = None;
                    }
                    let rec = self.apply_action(
                        track_id,
                        pt.action,
                        pt.target_state,
                        pt.trigger_tick,
                        true,
                    )?;
                    executed.push(rec);
                    let post_delta = target_tick.saturating_sub(pt.trigger_tick);
                    self.advance_playhead(track_id, post_delta);
                    continue;
                }
            }
            self.advance_playhead(track_id, delta_total);
        }

        self.current_tick = target_tick;
        Ok(executed)
    }

    pub fn multiply_track_length(
        &mut self,
        track_id: u16,
        factor: u32,
    ) -> Result<u64, LooperError> {
        if factor == 0 || factor > self.config.max_multiplier {
            return Err(LooperError::MultiplierOutOfRange {
                multiplier: factor,
                max_multiplier: self.config.max_multiplier,
            });
        }
        let new_len = {
            let track = self
                .tracks
                .get_mut(&track_id)
                .ok_or(LooperError::TrackNotFound(track_id))?;
            if track.base_length_ticks == 0 {
                return Err(LooperError::EmptyBaseLoop);
            }
            track.multiplier = factor;
            track.current_length_ticks = track.base_length_ticks.saturating_mul(u64::from(factor));
            if track.current_length_ticks > 0 {
                track.playhead_ticks %= track.current_length_ticks;
            }
            track.current_length_ticks
        };
        Ok(new_len)
    }

    pub fn toggle_half_speed(&mut self, track_id: u16) -> Result<PlaybackRate, LooperError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(LooperError::TrackNotFound(track_id))?;
        track.playback_rate = track.playback_rate.toggled();
        Ok(track.playback_rate)
    }

    pub fn toggle_reverse(&mut self, track_id: u16) -> Result<PlaybackDirection, LooperError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(LooperError::TrackNotFound(track_id))?;
        track.direction = track.direction.toggled();
        Ok(track.direction)
    }

    pub fn undo(&mut self, track_id: u16) -> Result<u64, LooperError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(LooperError::TrackNotFound(track_id))?;
        let layer = track
            .active_layers
            .pop()
            .ok_or(LooperError::UndoStackEmpty)?;
        let id = layer.layer_id;
        track.redo_layers.push(layer);
        Ok(id)
    }

    pub fn redo(&mut self, track_id: u16) -> Result<u64, LooperError> {
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(LooperError::TrackNotFound(track_id))?;
        if track.active_layers.len() >= self.config.max_layers_per_track {
            return Err(LooperError::LayerLimitExceeded {
                track_id,
                max_layers: self.config.max_layers_per_track,
            });
        }
        let layer = track.redo_layers.pop().ok_or(LooperError::RedoStackEmpty)?;
        let id = layer.layer_id;
        track.active_layers.push(layer);
        Ok(id)
    }

    fn advance_playhead(&mut self, track_id: u16, delta_ticks: u64) {
        if delta_ticks == 0 {
            return;
        }
        if let Some(track) = self.tracks.get_mut(&track_id) {
            if !matches!(
                track.state,
                LooperState::Playing | LooperState::Overdubbing | LooperState::Multiplying
            ) {
                return;
            }
            if track.current_length_ticks == 0 {
                return;
            }
            let effective_step = match track.playback_rate {
                PlaybackRate::Full => delta_ticks,
                PlaybackRate::Half => delta_ticks / 2,
            };
            let len = track.current_length_ticks;
            let wrapped = effective_step % len;
            track.playhead_ticks = match track.direction {
                PlaybackDirection::Forward => (track.playhead_ticks + wrapped) % len,
                PlaybackDirection::Reverse => (track.playhead_ticks + len - wrapped) % len,
            };
        }
    }

    fn apply_action(
        &mut self,
        track_id: u16,
        action: TransitionAction,
        target_state: LooperState,
        tick: u64,
        quantized: bool,
    ) -> Result<TransitionRecord, LooperError> {
        let max_layers = self.config.max_layers_per_track;
        let max_multiplier = self.config.max_multiplier;
        let bar_len = self.bar_ticks();
        let auto_sync = self.config.auto_sync_slaves_on_master_close;

        let from_state;
        let mut master_closed_len: Option<u64> = None;

        {
            let track = self
                .tracks
                .get_mut(&track_id)
                .ok_or(LooperError::TrackNotFound(track_id))?;
            from_state = track.state;

            match action {
                TransitionAction::StartBaseRecord => {
                    track.record_start_tick = tick;
                    track.state = LooperState::Recording;
                    track.playhead_ticks = 0;
                    track.pending_transition = None;
                }
                TransitionAction::CloseBaseRecordAndPlay => {
                    let raw_len = tick.saturating_sub(track.record_start_tick);
                    let loop_len = if raw_len == 0 { bar_len } else { raw_len };
                    track.base_length_ticks = loop_len;
                    track.current_length_ticks = loop_len;
                    track.multiplier = 1;
                    track.playhead_ticks = 0;
                    if track.active_layers.len() >= max_layers {
                        return Err(LooperError::LayerLimitExceeded {
                            track_id,
                            max_layers,
                        });
                    }
                    let id = track.next_layer_id;
                    track.next_layer_id = track.next_layer_id.saturating_add(1);
                    track.active_layers.push(OverdubLayer {
                        layer_id: id,
                        start_tick: track.record_start_tick,
                        length_ticks: loop_len,
                        gain_millies: 1000,
                        reverse_recorded: track.direction == PlaybackDirection::Reverse,
                        half_speed_recorded: track.playback_rate == PlaybackRate::Half,
                    });
                    track.redo_layers.clear();
                    track.state = target_state;
                    master_closed_len = Some(loop_len);
                }
                TransitionAction::StartOverdub => {
                    if from_state == LooperState::Recording {
                        let raw_len = tick.saturating_sub(track.record_start_tick);
                        let loop_len = if raw_len == 0 { bar_len } else { raw_len };
                        track.base_length_ticks = loop_len;
                        track.current_length_ticks = loop_len;
                        track.multiplier = 1;
                        let base_id = track.next_layer_id;
                        track.next_layer_id = track.next_layer_id.saturating_add(1);
                        track.active_layers.push(OverdubLayer {
                            layer_id: base_id,
                            start_tick: track.record_start_tick,
                            length_ticks: loop_len,
                            gain_millies: 1000,
                            reverse_recorded: track.direction == PlaybackDirection::Reverse,
                            half_speed_recorded: track.playback_rate == PlaybackRate::Half,
                        });
                        master_closed_len = Some(loop_len);
                    }
                    if track.active_layers.len() >= max_layers {
                        return Err(LooperError::LayerLimitExceeded {
                            track_id,
                            max_layers,
                        });
                    }
                    let id = track.next_layer_id;
                    track.next_layer_id = track.next_layer_id.saturating_add(1);
                    track.pending_layer_id = Some(id);
                    track.record_start_tick = tick;
                    track.redo_layers.clear();
                    track.state = LooperState::Overdubbing;
                }
                TransitionAction::CommitOverdubAndPlay => {
                    let layer_id = track.pending_layer_id.take().unwrap_or_else(|| {
                        let id = track.next_layer_id;
                        track.next_layer_id = track.next_layer_id.saturating_add(1);
                        id
                    });
                    let len = if track.current_length_ticks > 0 {
                        track.current_length_ticks
                    } else {
                        bar_len
                    };
                    track.active_layers.push(OverdubLayer {
                        layer_id,
                        start_tick: track.record_start_tick,
                        length_ticks: len,
                        gain_millies: 1000,
                        reverse_recorded: track.direction == PlaybackDirection::Reverse,
                        half_speed_recorded: track.playback_rate == PlaybackRate::Half,
                    });
                    track.state = LooperState::Playing;
                }
                TransitionAction::UndoLastLayer => {
                    let layer = track
                        .active_layers
                        .pop()
                        .ok_or(LooperError::UndoStackEmpty)?;
                    track.redo_layers.push(layer);
                }
                TransitionAction::RedoLastLayer => {
                    if track.active_layers.len() >= max_layers {
                        return Err(LooperError::LayerLimitExceeded {
                            track_id,
                            max_layers,
                        });
                    }
                    let layer = track.redo_layers.pop().ok_or(LooperError::RedoStackEmpty)?;
                    track.active_layers.push(layer);
                }
                TransitionAction::EnterMultiply => {
                    track.record_start_tick = tick;
                    track.state = LooperState::Multiplying;
                }
                TransitionAction::CommitMultiplyAndPlay => {
                    if track.base_length_ticks == 0 {
                        return Err(LooperError::EmptyBaseLoop);
                    }
                    let elapsed = tick.saturating_sub(track.record_start_tick);
                    let added_cycles = if elapsed == 0 {
                        1
                    } else {
                        elapsed.div_ceil(track.base_length_ticks)
                    };
                    let next_mult = track
                        .multiplier
                        .saturating_add(added_cycles as u32)
                        .min(max_multiplier);
                    track.multiplier = next_mult;
                    track.current_length_ticks =
                        track.base_length_ticks.saturating_mul(u64::from(next_mult));
                    track.playhead_ticks %= track.current_length_ticks;
                    track.state = LooperState::Playing;
                }
                TransitionAction::StopPlayback => {
                    track.pending_layer_id = None;
                    track.pending_transition = None;
                    track.state = LooperState::Stopped;
                }
                TransitionAction::ResumePlayback => {
                    track.playhead_ticks = 0;
                    track.state = LooperState::Playing;
                }
                TransitionAction::ClearTrack => {
                    track.state = LooperState::Empty;
                    track.base_length_ticks = 0;
                    track.current_length_ticks = 0;
                    track.multiplier = 1;
                    track.active_layers.clear();
                    track.redo_layers.clear();
                    track.pending_layer_id = None;
                    track.pending_transition = None;
                    track.playhead_ticks = 0;
                }
                TransitionAction::ToggleHalfSpeed => {
                    track.playback_rate = track.playback_rate.toggled();
                }
                TransitionAction::ToggleReverse => {
                    track.direction = track.direction.toggled();
                }
                TransitionAction::NoOp => {}
            }
        }

        if let Some(loop_len) = master_closed_len {
            if self.master_track_id.is_none() {
                self.master_track_id = Some(track_id);
                if auto_sync {
                    let slave_ids: Vec<u16> = self.synced_tracks.iter().copied().collect();
                    for sid in slave_ids {
                        if sid != track_id {
                            if let Some(slave) = self.tracks.get_mut(&sid) {
                                if slave.base_length_ticks == 0 {
                                    slave.base_length_ticks = loop_len;
                                    slave.current_length_ticks = loop_len;
                                    slave.multiplier = 1;
                                }
                            }
                        }
                    }
                }
            }
        }

        if action == TransitionAction::ClearTrack && self.master_track_id == Some(track_id) {
            self.master_track_id = None;
        }

        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        let record = TransitionRecord {
            seq,
            track_id,
            tick,
            from: from_state,
            to: self
                .tracks
                .get(&track_id)
                .map(|t| t.state)
                .unwrap_or(LooperState::Empty),
            action,
            quantized,
        };
        self.history.push(record.clone());
        Ok(record)
    }
}
