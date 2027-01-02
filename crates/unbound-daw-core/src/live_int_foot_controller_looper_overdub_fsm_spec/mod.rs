use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub type TrackId = u16;
pub type PedalId = u8;
pub type LayerId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalMode {
    SinglePedal,
    MultiPedal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalGesture {
    ShortPress,
    DoubleTap,
    LongPress,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalRole {
    CycleMain,
    RecordPlayOverdub,
    UndoRedo,
    StopClear,
    TrackSelectNext,
    MultiplyCycle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PedalEdge {
    Press,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalConfig {
    pub debounce_ms: u64,
    pub double_tap_window_ms: u64,
    pub long_press_ms: u64,
    pub mode: PedalMode,
}

impl PedalConfig {
    pub fn default_config(mode: PedalMode) -> Self {
        Self {
            debounce_ms: 20,
            double_tap_window_ms: 260,
            long_press_ms: 650,
            mode,
        }
    }

    pub fn validate(&self) -> Result<(), LooperFsmError> {
        if self.debounce_ms == 0 {
            return Err(LooperFsmError::InvalidConfig(
                "防抖时间必须大于 0 毫秒".to_string(),
            ));
        }
        if self.double_tap_window_ms <= self.debounce_ms {
            return Err(LooperFsmError::InvalidConfig(
                "双击判定窗口必须大于防抖时间".to_string(),
            ));
        }
        if self.long_press_ms <= self.double_tap_window_ms {
            return Err(LooperFsmError::InvalidConfig(
                "长按判定阈值必须大于双击判定窗口".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalInputEvent {
    pub pedal_id: PedalId,
    pub edge: PedalEdge,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecognizedGesture {
    pub pedal_id: PedalId,
    pub gesture: PedalGesture,
    pub emitted_at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PedalChannelState {
    is_pressed: bool,
    last_edge_ms: Option<u64>,
    press_start_ms: Option<u64>,
    long_emitted_for_hold: bool,
    pending_first_release_ms: Option<u64>,
}

impl PedalChannelState {
    fn new() -> Self {
        Self {
            is_pressed: false,
            last_edge_ms: None,
            press_start_ms: None,
            long_emitted_for_hold: false,
            pending_first_release_ms: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PedalRecognizer {
    config: PedalConfig,
    last_clock_ms: u64,
    channels: BTreeMap<PedalId, PedalChannelState>,
    bindings: BTreeMap<PedalId, PedalRole>,
}

impl PedalRecognizer {
    pub fn new(config: PedalConfig) -> Result<Self, LooperFsmError> {
        config.validate()?;
        let mut bindings = BTreeMap::new();
        match config.mode {
            PedalMode::SinglePedal => {
                bindings.insert(0, PedalRole::CycleMain);
            }
            PedalMode::MultiPedal => {
                bindings.insert(0, PedalRole::RecordPlayOverdub);
                bindings.insert(1, PedalRole::UndoRedo);
                bindings.insert(2, PedalRole::StopClear);
                bindings.insert(3, PedalRole::TrackSelectNext);
                bindings.insert(4, PedalRole::MultiplyCycle);
            }
        }
        Ok(Self {
            config,
            last_clock_ms: 0,
            channels: BTreeMap::new(),
            bindings,
        })
    }

    pub fn config(&self) -> PedalConfig {
        self.config
    }

    pub fn bind_pedal(&mut self, pedal_id: PedalId, role: PedalRole) {
        self.bindings.insert(pedal_id, role);
    }

    pub fn role_of(&self, pedal_id: PedalId) -> Option<PedalRole> {
        self.bindings.get(&pedal_id).copied()
    }

    pub fn is_pressed(&self, pedal_id: PedalId) -> bool {
        match self.channels.get(&pedal_id) {
            Some(c) => c.is_pressed,
            None => false,
        }
    }

    pub fn process_edge(
        &mut self,
        event: PedalInputEvent,
    ) -> Result<Vec<RecognizedGesture>, LooperFsmError> {
        if event.timestamp_ms < self.last_clock_ms {
            return Err(LooperFsmError::NonMonotonicTimestamp {
                previous_ms: self.last_clock_ms,
                received_ms: event.timestamp_ms,
            });
        }
        if !self.bindings.contains_key(&event.pedal_id) {
            return Err(LooperFsmError::UnboundPedal(event.pedal_id));
        }

        let mut emitted = self.tick(event.timestamp_ms)?;
        let ch = self
            .channels
            .entry(event.pedal_id)
            .or_insert_with(PedalChannelState::new);

        if let Some(last_ms) = ch.last_edge_ms {
            if event.timestamp_ms.saturating_sub(last_ms) < self.config.debounce_ms {
                return Ok(emitted);
            }
        }

        match event.edge {
            PedalEdge::Press => {
                if ch.is_pressed {
                    return Ok(emitted);
                }
                ch.is_pressed = true;
                ch.last_edge_ms = Some(event.timestamp_ms);
                ch.press_start_ms = Some(event.timestamp_ms);
                ch.long_emitted_for_hold = false;
            }
            PedalEdge::Release => {
                if !ch.is_pressed {
                    return Ok(emitted);
                }
                ch.is_pressed = false;
                ch.last_edge_ms = Some(event.timestamp_ms);
                let held_long = ch.long_emitted_for_hold;
                ch.press_start_ms = None;
                ch.long_emitted_for_hold = false;

                if held_long {
                    ch.pending_first_release_ms = None;
                    return Ok(emitted);
                }

                if let Some(first_rel_ms) = ch.pending_first_release_ms {
                    if event.timestamp_ms.saturating_sub(first_rel_ms)
                        <= self.config.double_tap_window_ms
                    {
                        ch.pending_first_release_ms = None;
                        emitted.push(RecognizedGesture {
                            pedal_id: event.pedal_id,
                            gesture: PedalGesture::DoubleTap,
                            emitted_at_ms: event.timestamp_ms,
                        });
                    } else {
                        ch.pending_first_release_ms = Some(event.timestamp_ms);
                    }
                } else {
                    ch.pending_first_release_ms = Some(event.timestamp_ms);
                }
            }
        }

        Ok(emitted)
    }

    pub fn tick(&mut self, now_ms: u64) -> Result<Vec<RecognizedGesture>, LooperFsmError> {
        if now_ms < self.last_clock_ms {
            return Err(LooperFsmError::NonMonotonicTimestamp {
                previous_ms: self.last_clock_ms,
                received_ms: now_ms,
            });
        }
        self.last_clock_ms = now_ms;

        let mut emitted = Vec::new();
        for (&pedal_id, ch) in self.channels.iter_mut() {
            if ch.is_pressed && !ch.long_emitted_for_hold {
                if let Some(start_ms) = ch.press_start_ms {
                    if now_ms.saturating_sub(start_ms) >= self.config.long_press_ms {
                        ch.long_emitted_for_hold = true;
                        ch.pending_first_release_ms = None;
                        emitted.push(RecognizedGesture {
                            pedal_id,
                            gesture: PedalGesture::LongPress,
                            emitted_at_ms: now_ms,
                        });
                    }
                }
            }

            if !ch.is_pressed {
                if let Some(first_rel_ms) = ch.pending_first_release_ms {
                    if now_ms.saturating_sub(first_rel_ms) > self.config.double_tap_window_ms {
                        ch.pending_first_release_ms = None;
                        emitted.push(RecognizedGesture {
                            pedal_id,
                            gesture: PedalGesture::ShortPress,
                            emitted_at_ms: now_ms,
                        });
                    }
                }
            }
        }

        Ok(emitted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MultiplyFactor {
    OneX,
    TwoX,
    FourX,
}

impl MultiplyFactor {
    pub fn as_u32(self) -> u32 {
        match self {
            MultiplyFactor::OneX => 1,
            MultiplyFactor::TwoX => 2,
            MultiplyFactor::FourX => 4,
        }
    }

    pub fn next_cycle(self) -> Self {
        match self {
            MultiplyFactor::OneX => MultiplyFactor::TwoX,
            MultiplyFactor::TwoX => MultiplyFactor::FourX,
            MultiplyFactor::FourX => MultiplyFactor::OneX,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportMeter {
    pub beats_per_bar: u8,
    pub samples_per_beat: u64,
}

impl TransportMeter {
    pub fn new(beats_per_bar: u8, samples_per_beat: u64) -> Result<Self, LooperFsmError> {
        if beats_per_bar == 0 {
            return Err(LooperFsmError::InvalidConfig(
                "每小节拍数必须大于 0".to_string(),
            ));
        }
        if samples_per_beat == 0 {
            return Err(LooperFsmError::InvalidConfig(
                "每拍采样数必须大于 0".to_string(),
            ));
        }
        Ok(Self {
            beats_per_bar,
            samples_per_beat,
        })
    }

    pub fn samples_per_bar(self) -> u64 {
        self.samples_per_beat
            .saturating_mul(u64::from(self.beats_per_bar))
    }

    pub fn is_bar_boundary(self, sample_pos: u64) -> bool {
        let bar = self.samples_per_bar();
        bar > 0 && sample_pos % bar == 0
    }

    pub fn next_bar_boundary(self, sample_pos: u64) -> u64 {
        let bar = self.samples_per_bar();
        if bar == 0 {
            return sample_pos;
        }
        let rem = sample_pos % bar;
        if rem == 0 {
            sample_pos
        } else {
            sample_pos.saturating_add(bar - rem)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeMode {
    Immediate,
    NextBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LooperTrackState {
    Empty,
    ArmedRecord,
    Recording,
    Playing,
    Overdubbing,
    Stopped,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverdubLayer {
    pub layer_id: LayerId,
    pub tag: String,
    pub length_samples: u64,
    pub peak_gain_milli: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LooperCommand {
    StartRecord,
    CommitRecord,
    StartOverdub,
    CommitOverdub,
    Play,
    Stop,
    Undo,
    Redo,
    Clear,
    SetMultiply(MultiplyFactor),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingTransition {
    pub track_id: TrackId,
    pub command: LooperCommand,
    pub target_sample: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AppliedTransitionEvent {
    pub track_id: TrackId,
    pub command: LooperCommand,
    pub previous_state: LooperTrackState,
    pub next_state: LooperTrackState,
    pub applied_at_sample: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LooperFsmError {
    InvalidConfig(String),
    NonMonotonicTimestamp {
        previous_ms: u64,
        received_ms: u64,
    },
    UnboundPedal(PedalId),
    TrackNotFound(TrackId),
    TrackAlreadyExists(TrackId),
    InvalidStateTransition {
        track_id: TrackId,
        state: LooperTrackState,
        command: String,
    },
    EmptyUndoStack(TrackId),
    EmptyRedoStack(TrackId),
    CannotUndoBaseLayer(TrackId),
    InvalidLayerLength(u64),
    SyncLengthMismatch {
        track_id: TrackId,
        target_samples: u64,
        actual_samples: u64,
    },
    EmptyTrackSet,
}

impl fmt::Display for LooperFsmError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LooperFsmError::InvalidConfig(msg) => write!(f, "配置无效：{}", msg),
            LooperFsmError::NonMonotonicTimestamp {
                previous_ms,
                received_ms,
            } => write!(
                f,
                "时间戳必须单调递增：上一时刻 {} 毫秒，收到 {} 毫秒",
                previous_ms, received_ms
            ),
            LooperFsmError::UnboundPedal(id) => write!(f, "踏板 {} 未绑定功能", id),
            LooperFsmError::TrackNotFound(id) => write!(f, "未找到循环轨道 {}", id),
            LooperFsmError::TrackAlreadyExists(id) => write!(f, "循环轨道 {} 已存在", id),
            LooperFsmError::InvalidStateTransition {
                track_id,
                state,
                command,
            } => write!(
                f,
                "轨道 {} 当前处于 {:?} 状态，无法执行指令 {}",
                track_id, state, command
            ),
            LooperFsmError::EmptyUndoStack(id) => write!(f, "轨道 {} 撤销栈为空", id),
            LooperFsmError::EmptyRedoStack(id) => write!(f, "轨道 {} 重做栈为空", id),
            LooperFsmError::CannotUndoBaseLayer(id) => {
                write!(f, "轨道 {} 仅剩基础录音层，无法继续撤销叠录层", id)
            }
            LooperFsmError::InvalidLayerLength(len) => {
                write!(f, "录音层长度无效：{} 采样", len)
            }
            LooperFsmError::SyncLengthMismatch {
                track_id,
                target_samples,
                actual_samples,
            } => write!(
                f,
                "轨道 {} 倍增同步长度不匹配：目标 {} 采样，实际 {} 采样",
                track_id, target_samples, actual_samples
            ),
            LooperFsmError::EmptyTrackSet => write!(f, "循环器中没有任何可用轨道"),
        }
    }
}

impl std::error::Error for LooperFsmError {}

#[derive(Debug, Clone)]
pub struct LooperTrack {
    pub id: TrackId,
    state: LooperTrackState,
    multiply: MultiplyFactor,
    base_length_samples: u64,
    active_length_samples: u64,
    playhead_sample: u64,
    record_start_sample: Option<u64>,
    next_layer_seq: LayerId,
    layers: Vec<OverdubLayer>,
    redo_stack: Vec<OverdubLayer>,
    max_undo_depth: usize,
}

impl LooperTrack {
    pub fn new(id: TrackId, max_undo_depth: usize) -> Result<Self, LooperFsmError> {
        if max_undo_depth == 0 {
            return Err(LooperFsmError::InvalidConfig(
                "最大撤销深度必须大于 0".to_string(),
            ));
        }
        Ok(Self {
            id,
            state: LooperTrackState::Empty,
            multiply: MultiplyFactor::OneX,
            base_length_samples: 0,
            active_length_samples: 0,
            playhead_sample: 0,
            record_start_sample: None,
            next_layer_seq: 1,
            layers: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth,
        })
    }

    pub fn state(&self) -> LooperTrackState {
        self.state
    }

    pub fn multiply(&self) -> MultiplyFactor {
        self.multiply
    }

    pub fn base_length_samples(&self) -> u64 {
        self.base_length_samples
    }

    pub fn active_length_samples(&self) -> u64 {
        self.active_length_samples
    }

    pub fn playhead_sample(&self) -> u64 {
        self.playhead_sample
    }

    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    pub fn redo_count(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn layers(&self) -> &[OverdubLayer] {
        &self.layers
    }

    pub fn has_audio(&self) -> bool {
        !self.layers.is_empty()
    }

    pub fn snapshot(&self) -> TrackSnapshot {
        TrackSnapshot {
            track_id: self.id,
            state: self.state,
            multiply: self.multiply,
            base_length_samples: self.base_length_samples,
            active_length_samples: self.active_length_samples,
            playhead_sample: self.playhead_sample,
            layer_count: self.layers.len(),
            redo_count: self.redo_stack.len(),
        }
    }

    fn allocate_layer_id(&mut self) -> LayerId {
        let id = self.next_layer_seq;
        self.next_layer_seq = self.next_layer_seq.saturating_add(1);
        id
    }

    fn advance_playhead(&mut self, delta_samples: u64) {
        if self.active_length_samples == 0 {
            self.playhead_sample = 0;
            return;
        }
        match self.state {
            LooperTrackState::Playing | LooperTrackState::Overdubbing => {
                self.playhead_sample =
                    self.playhead_sample.saturating_add(delta_samples) % self.active_length_samples;
            }
            LooperTrackState::Recording => {
                self.playhead_sample = self.playhead_sample.saturating_add(delta_samples);
            }
            LooperTrackState::Empty | LooperTrackState::ArmedRecord | LooperTrackState::Stopped => {
            }
        }
    }

    fn apply_multiply_factor(&mut self, factor: MultiplyFactor) {
        self.multiply = factor;
        if self.base_length_samples > 0 {
            self.active_length_samples = self
                .base_length_samples
                .saturating_mul(u64::from(factor.as_u32()));
            if self.active_length_samples > 0 {
                self.playhead_sample %= self.active_length_samples;
            }
        }
    }

    fn reset_to_empty(&mut self) {
        self.state = LooperTrackState::Empty;
        self.base_length_samples = 0;
        self.active_length_samples = 0;
        self.playhead_sample = 0;
        self.record_start_sample = None;
        self.layers.clear();
        self.redo_stack.clear();
        self.multiply = MultiplyFactor::OneX;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackSnapshot {
    pub track_id: TrackId,
    pub state: LooperTrackState,
    pub multiply: MultiplyFactor,
    pub base_length_samples: u64,
    pub active_length_samples: u64,
    pub playhead_sample: u64,
    pub layer_count: usize,
    pub redo_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSnapshot {
    pub current_sample: u64,
    pub selected_track: TrackId,
    pub master_track: Option<TrackId>,
    pub master_base_length_samples: u64,
    pub pending_count: usize,
    pub tracks: BTreeMap<TrackId, TrackSnapshot>,
}

#[derive(Debug, Clone)]
pub struct LooperOverdubEngine {
    meter: TransportMeter,
    quantize: QuantizeMode,
    current_sample: u64,
    selected_track: TrackId,
    master_track: Option<TrackId>,
    master_base_length_samples: u64,
    tracks: BTreeMap<TrackId, LooperTrack>,
    pending: BTreeMap<TrackId, PendingTransition>,
    muted_tracks: BTreeSet<TrackId>,
    sync_enabled_tracks: BTreeSet<TrackId>,
}

impl LooperOverdubEngine {
    pub fn new(
        meter: TransportMeter,
        quantize: QuantizeMode,
        track_count: TrackId,
        max_undo_depth: usize,
    ) -> Result<Self, LooperFsmError> {
        if track_count == 0 {
            return Err(LooperFsmError::EmptyTrackSet);
        }
        let mut tracks = BTreeMap::new();
        let mut sync_enabled_tracks = BTreeSet::new();
        for id in 0..track_count {
            let track = LooperTrack::new(id, max_undo_depth)?;
            tracks.insert(id, track);
            sync_enabled_tracks.insert(id);
        }
        Ok(Self {
            meter,
            quantize,
            current_sample: 0,
            selected_track: 0,
            master_track: None,
            master_base_length_samples: 0,
            tracks,
            pending: BTreeMap::new(),
            muted_tracks: BTreeSet::new(),
            sync_enabled_tracks,
        })
    }

    pub fn meter(&self) -> TransportMeter {
        self.meter
    }

    pub fn quantize(&self) -> QuantizeMode {
        self.quantize
    }

    pub fn set_quantize(&mut self, quantize: QuantizeMode) {
        self.quantize = quantize;
    }

    pub fn current_sample(&self) -> u64 {
        self.current_sample
    }

    pub fn selected_track(&self) -> TrackId {
        self.selected_track
    }

    pub fn master_track(&self) -> Option<TrackId> {
        self.master_track
    }

    pub fn master_base_length_samples(&self) -> u64 {
        self.master_base_length_samples
    }

    pub fn track(&self, track_id: TrackId) -> Result<&LooperTrack, LooperFsmError> {
        self.tracks
            .get(&track_id)
            .ok_or(LooperFsmError::TrackNotFound(track_id))
    }

    pub fn pending_transition(&self, track_id: TrackId) -> Option<PendingTransition> {
        self.pending.get(&track_id).copied()
    }

    pub fn select_track(&mut self, track_id: TrackId) -> Result<(), LooperFsmError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(LooperFsmError::TrackNotFound(track_id));
        }
        self.selected_track = track_id;
        Ok(())
    }

    pub fn select_next_track(&mut self) -> Result<TrackId, LooperFsmError> {
        let ids: Vec<TrackId> = self.tracks.keys().copied().collect();
        if ids.is_empty() {
            return Err(LooperFsmError::EmptyTrackSet);
        }
        let pos = match ids.iter().position(|&id| id == self.selected_track) {
            Some(idx) => idx,
            None => 0,
        };
        let next = ids[(pos + 1) % ids.len()];
        self.selected_track = next;
        Ok(next)
    }

    pub fn set_track_muted(
        &mut self,
        track_id: TrackId,
        muted: bool,
    ) -> Result<(), LooperFsmError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(LooperFsmError::TrackNotFound(track_id));
        }
        if muted {
            self.muted_tracks.insert(track_id);
        } else {
            self.muted_tracks.remove(&track_id);
        }
        Ok(())
    }

    pub fn is_track_muted(&self, track_id: TrackId) -> bool {
        self.muted_tracks.contains(&track_id)
    }

    pub fn set_track_sync(
        &mut self,
        track_id: TrackId,
        enabled: bool,
    ) -> Result<(), LooperFsmError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(LooperFsmError::TrackNotFound(track_id));
        }
        if enabled {
            self.sync_enabled_tracks.insert(track_id);
        } else {
            self.sync_enabled_tracks.remove(&track_id);
        }
        Ok(())
    }

    pub fn is_track_synced(&self, track_id: TrackId) -> bool {
        self.sync_enabled_tracks.contains(&track_id)
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        let mut tracks = BTreeMap::new();
        for (&id, track) in &self.tracks {
            tracks.insert(id, track.snapshot());
        }
        EngineSnapshot {
            current_sample: self.current_sample,
            selected_track: self.selected_track,
            master_track: self.master_track,
            master_base_length_samples: self.master_base_length_samples,
            pending_count: self.pending.len(),
            tracks,
        }
    }

    pub fn dispatch_gesture(
        &mut self,
        recognizer: &PedalRecognizer,
        recognized: RecognizedGesture,
    ) -> Result<Option<AppliedTransitionEvent>, LooperFsmError> {
        let role = recognizer
            .role_of(recognized.pedal_id)
            .ok_or(LooperFsmError::UnboundPedal(recognized.pedal_id))?;
        let tid = self.selected_track;
        let state = self.track(tid)?.state();
        let redo_available = self.track(tid)?.redo_count() > 0;
        let current_mult = self.track(tid)?.multiply();

        let cmd = match (role, recognized.gesture) {
            (PedalRole::CycleMain, PedalGesture::ShortPress)
            | (PedalRole::RecordPlayOverdub, PedalGesture::ShortPress) => match state {
                LooperTrackState::Empty => LooperCommand::StartRecord,
                LooperTrackState::ArmedRecord => LooperCommand::Stop,
                LooperTrackState::Recording => LooperCommand::CommitRecord,
                LooperTrackState::Playing => LooperCommand::StartOverdub,
                LooperTrackState::Overdubbing => LooperCommand::CommitOverdub,
                LooperTrackState::Stopped => LooperCommand::Play,
            },
            (PedalRole::CycleMain, PedalGesture::DoubleTap) => match state {
                LooperTrackState::Empty => return Ok(None),
                _ => LooperCommand::Stop,
            },
            (PedalRole::CycleMain, PedalGesture::LongPress) => match state {
                LooperTrackState::Stopped | LooperTrackState::Empty => LooperCommand::Clear,
                _ if redo_available => LooperCommand::Redo,
                _ => LooperCommand::Undo,
            },
            (PedalRole::RecordPlayOverdub, PedalGesture::DoubleTap) => LooperCommand::Stop,
            (PedalRole::RecordPlayOverdub, PedalGesture::LongPress) => LooperCommand::Undo,
            (PedalRole::UndoRedo, PedalGesture::ShortPress) => LooperCommand::Undo,
            (PedalRole::UndoRedo, PedalGesture::DoubleTap)
            | (PedalRole::UndoRedo, PedalGesture::LongPress) => LooperCommand::Redo,
            (PedalRole::StopClear, PedalGesture::ShortPress) => LooperCommand::Stop,
            (PedalRole::StopClear, PedalGesture::DoubleTap)
            | (PedalRole::StopClear, PedalGesture::LongPress) => LooperCommand::Clear,
            (PedalRole::TrackSelectNext, PedalGesture::ShortPress) => {
                self.select_next_track()?;
                return Ok(None);
            }
            (PedalRole::TrackSelectNext, PedalGesture::DoubleTap)
            | (PedalRole::TrackSelectNext, PedalGesture::LongPress) => {
                let muted = self.is_track_muted(tid);
                self.set_track_muted(tid, !muted)?;
                return Ok(None);
            }
            (PedalRole::MultiplyCycle, PedalGesture::ShortPress) => {
                LooperCommand::SetMultiply(current_mult.next_cycle())
            }
            (PedalRole::MultiplyCycle, PedalGesture::DoubleTap)
            | (PedalRole::MultiplyCycle, PedalGesture::LongPress) => {
                LooperCommand::SetMultiply(MultiplyFactor::OneX)
            }
        };

        self.issue_command(tid, cmd)
    }

    pub fn issue_command(
        &mut self,
        track_id: TrackId,
        command: LooperCommand,
    ) -> Result<Option<AppliedTransitionEvent>, LooperFsmError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(LooperFsmError::TrackNotFound(track_id));
        }

        let should_quantize = match self.quantize {
            QuantizeMode::Immediate => false,
            QuantizeMode::NextBar => !self.meter.is_bar_boundary(self.current_sample),
        };

        if should_quantize && command_uses_bar_quantize(command) {
            let target_sample = self.meter.next_bar_boundary(self.current_sample);
            if matches!(command, LooperCommand::StartRecord) {
                if let Some(track) = self.tracks.get_mut(&track_id) {
                    if track.state != LooperTrackState::Empty
                        && track.state != LooperTrackState::Stopped
                    {
                        return Err(LooperFsmError::InvalidStateTransition {
                            track_id,
                            state: track.state,
                            command: command_label(command).to_string(),
                        });
                    }
                    track.state = LooperTrackState::ArmedRecord;
                }
            }
            self.pending.insert(
                track_id,
                PendingTransition {
                    track_id,
                    command,
                    target_sample,
                },
            );
            return Ok(None);
        }

        let event = self.apply_command_now(track_id, command)?;
        Ok(Some(event))
    }

    pub fn advance_samples(
        &mut self,
        delta_samples: u64,
    ) -> Result<Vec<AppliedTransitionEvent>, LooperFsmError> {
        let end_sample = self.current_sample.saturating_add(delta_samples);
        let mut events = Vec::new();

        loop {
            let next_due = self
                .pending
                .values()
                .filter(|p| p.target_sample <= end_sample)
                .min_by_key(|p| (p.target_sample, p.track_id))
                .copied();

            let Some(pending) = next_due else {
                break;
            };

            let step = pending.target_sample.saturating_sub(self.current_sample);
            if step > 0 {
                for track in self.tracks.values_mut() {
                    track.advance_playhead(step);
                }
                self.current_sample = pending.target_sample;
            }
            self.pending.remove(&pending.track_id);
            let event = self.apply_command_now(pending.track_id, pending.command)?;
            events.push(event);
        }

        let remaining = end_sample.saturating_sub(self.current_sample);
        if remaining > 0 {
            for track in self.tracks.values_mut() {
                track.advance_playhead(remaining);
            }
            self.current_sample = end_sample;
        }

        Ok(events)
    }

    fn apply_command_now(
        &mut self,
        track_id: TrackId,
        command: LooperCommand,
    ) -> Result<AppliedTransitionEvent, LooperFsmError> {
        let is_synced = self.sync_enabled_tracks.contains(&track_id);
        let master_len = self.master_base_length_samples;
        let master_id = self.master_track;
        let now_sample = self.current_sample;

        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(LooperFsmError::TrackNotFound(track_id))?;
        let previous_state = track.state;

        let mut new_master: Option<(TrackId, u64)> = None;
        let mut clear_master = false;

        match command {
            LooperCommand::StartRecord => match track.state {
                LooperTrackState::Empty
                | LooperTrackState::ArmedRecord
                | LooperTrackState::Stopped => {
                    track.state = LooperTrackState::Recording;
                    track.playhead_sample = 0;
                    track.record_start_sample = Some(now_sample);
                }
                _ => {
                    return Err(LooperFsmError::InvalidStateTransition {
                        track_id,
                        state: track.state,
                        command: command_label(command).to_string(),
                    });
                }
            },
            LooperCommand::CommitRecord => {
                if track.state != LooperTrackState::Recording {
                    return Err(LooperFsmError::InvalidStateTransition {
                        track_id,
                        state: track.state,
                        command: command_label(command).to_string(),
                    });
                }
                let raw_len = match track.record_start_sample {
                    Some(start) => now_sample.saturating_sub(start),
                    None => track.playhead_sample,
                };
                if raw_len == 0 {
                    return Err(LooperFsmError::InvalidLayerLength(0));
                }

                let final_base_len = if is_synced && master_len > 0 && master_id != Some(track_id) {
                    let required_len =
                        master_len.saturating_mul(u64::from(track.multiply.as_u32()));
                    if raw_len != required_len {
                        return Err(LooperFsmError::SyncLengthMismatch {
                            track_id,
                            target_samples: required_len,
                            actual_samples: raw_len,
                        });
                    }
                    master_len
                } else {
                    new_master = Some((track_id, raw_len));
                    raw_len
                };

                let layer_id = track.allocate_layer_id();
                track.layers.clear();
                track.redo_stack.clear();
                track.layers.push(OverdubLayer {
                    layer_id,
                    tag: format!("基础层-{}", layer_id),
                    length_samples: raw_len,
                    peak_gain_milli: 800,
                });
                track.base_length_samples = final_base_len;
                track.active_length_samples =
                    final_base_len.saturating_mul(u64::from(track.multiply.as_u32()));
                track.playhead_sample = 0;
                track.record_start_sample = None;
                track.state = LooperTrackState::Playing;
            }
            LooperCommand::StartOverdub => {
                if track.state != LooperTrackState::Playing {
                    return Err(LooperFsmError::InvalidStateTransition {
                        track_id,
                        state: track.state,
                        command: command_label(command).to_string(),
                    });
                }
                track.state = LooperTrackState::Overdubbing;
                track.record_start_sample = Some(now_sample);
            }
            LooperCommand::CommitOverdub => {
                if track.state != LooperTrackState::Overdubbing {
                    return Err(LooperFsmError::InvalidStateTransition {
                        track_id,
                        state: track.state,
                        command: command_label(command).to_string(),
                    });
                }
                let layer_id = track.allocate_layer_id();
                let len = track.active_length_samples;
                if len == 0 {
                    return Err(LooperFsmError::InvalidLayerLength(0));
                }
                if track.layers.len() >= track.max_undo_depth.saturating_add(1)
                    && track.layers.len() > 1
                {
                    track.layers.remove(1);
                }
                track.layers.push(OverdubLayer {
                    layer_id,
                    tag: format!("叠录层-{}", layer_id),
                    length_samples: len,
                    peak_gain_milli: 750,
                });
                track.redo_stack.clear();
                track.record_start_sample = None;
                track.state = LooperTrackState::Playing;
            }
            LooperCommand::Play => match track.state {
                LooperTrackState::Stopped | LooperTrackState::Overdubbing => {
                    if !track.has_audio() {
                        return Err(LooperFsmError::InvalidStateTransition {
                            track_id,
                            state: track.state,
                            command: command_label(command).to_string(),
                        });
                    }
                    track.record_start_sample = None;
                    track.state = LooperTrackState::Playing;
                }
                LooperTrackState::Playing => {}
                _ => {
                    return Err(LooperFsmError::InvalidStateTransition {
                        track_id,
                        state: track.state,
                        command: command_label(command).to_string(),
                    });
                }
            },
            LooperCommand::Stop => match track.state {
                LooperTrackState::Empty => {
                    return Err(LooperFsmError::InvalidStateTransition {
                        track_id,
                        state: track.state,
                        command: command_label(command).to_string(),
                    });
                }
                LooperTrackState::ArmedRecord | LooperTrackState::Recording => {
                    track.record_start_sample = None;
                    track.playhead_sample = 0;
                    track.state = if track.has_audio() {
                        LooperTrackState::Stopped
                    } else {
                        LooperTrackState::Empty
                    };
                }
                LooperTrackState::Playing | LooperTrackState::Overdubbing => {
                    track.record_start_sample = None;
                    track.state = LooperTrackState::Stopped;
                }
                LooperTrackState::Stopped => {}
            },
            LooperCommand::Undo => {
                if track.layers.is_empty() {
                    return Err(LooperFsmError::EmptyUndoStack(track_id));
                }
                if track.layers.len() == 1 {
                    return Err(LooperFsmError::CannotUndoBaseLayer(track_id));
                }
                if let Some(popped) = track.layers.pop() {
                    track.redo_stack.push(popped);
                }
                if track.state == LooperTrackState::Overdubbing {
                    track.state = LooperTrackState::Playing;
                }
            }
            LooperCommand::Redo => {
                let Some(restored) = track.redo_stack.pop() else {
                    return Err(LooperFsmError::EmptyRedoStack(track_id));
                };
                track.layers.push(restored);
            }
            LooperCommand::Clear => {
                track.reset_to_empty();
                if master_id == Some(track_id) {
                    clear_master = true;
                }
            }
            LooperCommand::SetMultiply(factor) => {
                track.apply_multiply_factor(factor);
            }
        }

        let next_state = track.state;

        if let Some((mid, mlen)) = new_master {
            if self.master_track.is_none() || self.master_track == Some(mid) {
                self.master_track = Some(mid);
                self.master_base_length_samples = mlen;
            }
        }
        if clear_master {
            let promoted = self
                .tracks
                .iter()
                .find(|(id, t)| {
                    **id != track_id && t.has_audio() && self.sync_enabled_tracks.contains(id)
                })
                .map(|(id, t)| (*id, t.base_length_samples));
            match promoted {
                Some((pid, plen)) => {
                    self.master_track = Some(pid);
                    self.master_base_length_samples = plen;
                }
                None => {
                    self.master_track = None;
                    self.master_base_length_samples = 0;
                }
            }
        }

        Ok(AppliedTransitionEvent {
            track_id,
            command,
            previous_state,
            next_state,
            applied_at_sample: now_sample,
        })
    }
}

fn command_uses_bar_quantize(command: LooperCommand) -> bool {
    matches!(
        command,
        LooperCommand::StartRecord
            | LooperCommand::CommitRecord
            | LooperCommand::StartOverdub
            | LooperCommand::CommitOverdub
            | LooperCommand::Stop
            | LooperCommand::Clear
            | LooperCommand::SetMultiply(_)
    )
}

fn command_label(command: LooperCommand) -> &'static str {
    match command {
        LooperCommand::StartRecord => "开始录制",
        LooperCommand::CommitRecord => "结束录制",
        LooperCommand::StartOverdub => "开始叠录",
        LooperCommand::CommitOverdub => "结束叠录",
        LooperCommand::Play => "播放",
        LooperCommand::Stop => "停止",
        LooperCommand::Undo => "撤销",
        LooperCommand::Redo => "重做",
        LooperCommand::Clear => "清空",
        LooperCommand::SetMultiply(_) => "切换倍增系数",
    }
}

#[cfg(test)]
mod tests;
