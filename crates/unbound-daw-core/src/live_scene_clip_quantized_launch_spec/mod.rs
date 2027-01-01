use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const GRID_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum LaunchSpecError {
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidTempo {
        bpm: f64,
    },
    InvalidBeatPosition {
        beats: f64,
    },
    InvalidLoopLength {
        length_beats: f64,
    },
    InvalidTrackId {
        track_id: usize,
    },
    InvalidSlotIndex {
        track_id: usize,
        slot_index: usize,
        slot_count: usize,
    },
    InvalidSceneIndex {
        scene_index: usize,
        scene_count: usize,
    },
    EmptyClipSlot {
        track_id: usize,
        slot_index: usize,
    },
    DuplicateTrackId {
        track_id: usize,
    },
    DuplicateSceneTrack {
        track_id: usize,
    },
    InvalidFollowActionChance {
        chance_percent: u8,
    },
    InvalidFollowActionDuration {
        bars: u32,
        beats: f64,
    },
    InvalidRollPercent {
        roll_percent: u8,
    },
    InvalidFollowActionTarget {
        track_id: usize,
        source_slot: usize,
        reason: &'static str,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
}

impl fmt::Display for LaunchSpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(formatter, "拍号无效：{}/{}", numerator, denominator)
            }
            Self::InvalidTempo { bpm } => {
                write!(formatter, "速度无效：{} BPM", bpm)
            }
            Self::InvalidBeatPosition { beats } => {
                write!(formatter, "拍位无效：{}", beats)
            }
            Self::InvalidLoopLength { length_beats } => {
                write!(formatter, "乐句循环长度无效：{} 拍", length_beats)
            }
            Self::InvalidTrackId { track_id } => {
                write!(formatter, "音轨编号不存在：{}", track_id)
            }
            Self::InvalidSlotIndex {
                track_id,
                slot_index,
                slot_count,
            } => {
                write!(
                    formatter,
                    "音轨 {} 乐句槽位索引越界：{}（总数 {}）",
                    track_id, slot_index, slot_count
                )
            }
            Self::InvalidSceneIndex {
                scene_index,
                scene_count,
            } => {
                write!(
                    formatter,
                    "场景索引越界：{}（总数 {}）",
                    scene_index, scene_count
                )
            }
            Self::EmptyClipSlot {
                track_id,
                slot_index,
            } => {
                write!(formatter, "音轨 {} 槽位 {} 为空乐句", track_id, slot_index)
            }
            Self::DuplicateTrackId { track_id } => {
                write!(formatter, "音轨编号重复：{}", track_id)
            }
            Self::DuplicateSceneTrack { track_id } => {
                write!(formatter, "场景中包含重复音轨：{}", track_id)
            }
            Self::InvalidFollowActionChance { chance_percent } => {
                write!(
                    formatter,
                    "后续动作主分支概率超出范围：{}%（需为 0 至 100）",
                    chance_percent
                )
            }
            Self::InvalidFollowActionDuration { bars, beats } => {
                write!(
                    formatter,
                    "后续动作等待时长无效：{} 小节 {} 拍",
                    bars, beats
                )
            }
            Self::InvalidRollPercent { roll_percent } => {
                write!(
                    formatter,
                    "后续动作掷骰值超出范围：{}（需为 0 至 99）",
                    roll_percent
                )
            }
            Self::InvalidFollowActionTarget {
                track_id,
                source_slot,
                reason,
            } => {
                write!(
                    formatter,
                    "音轨 {} 槽位 {} 后续动作目标无效：{}",
                    track_id, source_slot, reason
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(formatter, "数值计算溢出：{}", context)
            }
        }
    }
}

impl std::error::Error for LaunchSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, LaunchSpecError> {
        let valid_numerator = (1..=32).contains(&numerator);
        let valid_denominator = (1..=32).contains(&denominator) && denominator.is_power_of_two();
        if !valid_numerator || !valid_denominator {
            return Err(LaunchSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beats_per_bar(&self) -> f64 {
        f64::from(self.numerator) * 4.0 / f64::from(self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchQuantization {
    None,
    Sixteenth,
    Eighth,
    OneBeat,
    OneBar,
    TwoBars,
    FourBars,
}

impl LaunchQuantization {
    pub fn interval_beats(&self, time_sig: TimeSignature) -> Option<f64> {
        match self {
            Self::None => None,
            Self::Sixteenth => Some(0.25),
            Self::Eighth => Some(0.5),
            Self::OneBeat => Some(1.0),
            Self::OneBar => Some(time_sig.beats_per_bar()),
            Self::TwoBars => Some(time_sig.beats_per_bar() * 2.0),
            Self::FourBars => Some(time_sig.beats_per_bar() * 4.0),
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::None => "无量化",
            Self::Sixteenth => "十六分音符",
            Self::Eighth => "八分音符",
            Self::OneBeat => "一拍",
            Self::OneBar => "一小节",
            Self::TwoBars => "两小节",
            Self::FourBars => "四小节",
        }
    }

    pub fn next_launch_beat(
        &self,
        current_beat: f64,
        time_sig: TimeSignature,
    ) -> Result<f64, LaunchSpecError> {
        validate_beat_position(current_beat)?;
        let Some(interval) = self.interval_beats(time_sig) else {
            return Ok(current_beat);
        };
        let scaled = current_beat / interval;
        let nearest = scaled.round();
        if (scaled - nearest).abs() <= GRID_EPSILON {
            let aligned = nearest * interval;
            if !aligned.is_finite() {
                return Err(LaunchSpecError::ArithmeticOverflow {
                    context: "对齐量化网格拍位",
                });
            }
            return Ok(aligned);
        }
        let next = scaled.ceil() * interval;
        if !next.is_finite() {
            return Err(LaunchSpecError::ArithmeticOverflow {
                context: "推进至下一量化网格拍位",
            });
        }
        Ok(next)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipQuantizationOverride {
    InheritGlobal,
    Override(LaunchQuantization),
}

impl ClipQuantizationOverride {
    pub fn resolve(&self, global: LaunchQuantization) -> LaunchQuantization {
        match self {
            Self::InheritGlobal => global,
            Self::Override(custom) => *custom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

impl LaunchMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Trigger => "触发",
            Self::Gate => "门限",
            Self::Toggle => "切换",
            Self::Repeat => "重复",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClipPlayState {
    Stopped,
    QueuedToLaunch {
        launch_beat: f64,
        start_offset_beats: f64,
    },
    Playing {
        started_at_beat: f64,
        start_offset_beats: f64,
    },
    QueuedToStop {
        stop_beat: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionKind {
    None,
    Stop,
    PlayAgain,
    NextClip,
    PreviousClip,
    FirstClip,
    LastClip,
    AnyClip,
    OtherClip,
}

impl FollowActionKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::None => "无动作",
            Self::Stop => "停止音轨",
            Self::PlayAgain => "重播当前乐句",
            Self::NextClip => "下一乐句",
            Self::PreviousClip => "上一乐句",
            Self::FirstClip => "首个乐句",
            Self::LastClip => "末尾乐句",
            Self::AnyClip => "任意乐句",
            Self::OtherClip => "其他乐句",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowActionTarget {
    NoOp,
    StopTrack,
    LaunchSlot { slot_index: usize },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FollowActionSpec {
    pub after_bars: u32,
    pub after_beats: f64,
    pub primary: FollowActionKind,
    pub secondary: FollowActionKind,
    pub primary_chance_percent: u8,
}

impl FollowActionSpec {
    pub fn total_duration_beats(&self, time_sig: TimeSignature) -> Result<f64, LaunchSpecError> {
        if !self.after_beats.is_finite() || self.after_beats < 0.0 {
            return Err(LaunchSpecError::InvalidFollowActionDuration {
                bars: self.after_bars,
                beats: self.after_beats,
            });
        }
        let total = f64::from(self.after_bars) * time_sig.beats_per_bar() + self.after_beats;
        if !total.is_finite() || total <= 0.0 {
            return Err(LaunchSpecError::InvalidFollowActionDuration {
                bars: self.after_bars,
                beats: self.after_beats,
            });
        }
        Ok(total)
    }

    pub fn validate(&self, time_sig: TimeSignature) -> Result<(), LaunchSpecError> {
        if self.primary_chance_percent > 100 {
            return Err(LaunchSpecError::InvalidFollowActionChance {
                chance_percent: self.primary_chance_percent,
            });
        }
        let _ = self.total_duration_beats(time_sig)?;
        Ok(())
    }

    pub fn select_action(&self, roll_percent: u8) -> Result<FollowActionKind, LaunchSpecError> {
        if roll_percent >= 100 {
            return Err(LaunchSpecError::InvalidRollPercent { roll_percent });
        }
        if roll_percent < self.primary_chance_percent {
            Ok(self.primary)
        } else {
            Ok(self.secondary)
        }
    }

    pub fn resolve_target_slot(
        &self,
        track_id: usize,
        source_slot: usize,
        populated_slots: &[bool],
        action: FollowActionKind,
        pick_index: usize,
    ) -> Result<FollowActionTarget, LaunchSpecError> {
        if source_slot >= populated_slots.len() {
            return Err(LaunchSpecError::InvalidSlotIndex {
                track_id,
                slot_index: source_slot,
                slot_count: populated_slots.len(),
            });
        }
        let all_populated: Vec<usize> = populated_slots
            .iter()
            .enumerate()
            .filter_map(|(idx, exists)| if *exists { Some(idx) } else { None })
            .collect();
        match action {
            FollowActionKind::None => Ok(FollowActionTarget::NoOp),
            FollowActionKind::Stop => Ok(FollowActionTarget::StopTrack),
            FollowActionKind::PlayAgain => {
                if !populated_slots[source_slot] {
                    return Err(LaunchSpecError::InvalidFollowActionTarget {
                        track_id,
                        source_slot,
                        reason: "当前槽位无乐句可重播",
                    });
                }
                Ok(FollowActionTarget::LaunchSlot {
                    slot_index: source_slot,
                })
            }
            FollowActionKind::NextClip => {
                let next = populated_slots
                    .iter()
                    .enumerate()
                    .skip(source_slot + 1)
                    .find_map(|(idx, exists)| if *exists { Some(idx) } else { None });
                match next {
                    Some(slot_index) => Ok(FollowActionTarget::LaunchSlot { slot_index }),
                    None => Ok(FollowActionTarget::StopTrack),
                }
            }
            FollowActionKind::PreviousClip => {
                let prev = populated_slots
                    .iter()
                    .enumerate()
                    .take(source_slot)
                    .rev()
                    .find_map(|(idx, exists)| if *exists { Some(idx) } else { None });
                match prev {
                    Some(slot_index) => Ok(FollowActionTarget::LaunchSlot { slot_index }),
                    None => Ok(FollowActionTarget::StopTrack),
                }
            }
            FollowActionKind::FirstClip => match all_populated.first().copied() {
                Some(slot_index) => Ok(FollowActionTarget::LaunchSlot { slot_index }),
                None => Err(LaunchSpecError::InvalidFollowActionTarget {
                    track_id,
                    source_slot,
                    reason: "音轨没有可用乐句",
                }),
            },
            FollowActionKind::LastClip => match all_populated.last().copied() {
                Some(slot_index) => Ok(FollowActionTarget::LaunchSlot { slot_index }),
                None => Err(LaunchSpecError::InvalidFollowActionTarget {
                    track_id,
                    source_slot,
                    reason: "音轨没有可用乐句",
                }),
            },
            FollowActionKind::AnyClip => {
                if all_populated.is_empty() {
                    return Err(LaunchSpecError::InvalidFollowActionTarget {
                        track_id,
                        source_slot,
                        reason: "音轨没有可用乐句",
                    });
                }
                let chosen = all_populated[pick_index % all_populated.len()];
                Ok(FollowActionTarget::LaunchSlot { slot_index: chosen })
            }
            FollowActionKind::OtherClip => {
                let others: Vec<usize> = all_populated
                    .into_iter()
                    .filter(|idx| *idx != source_slot)
                    .collect();
                if others.is_empty() {
                    return Err(LaunchSpecError::InvalidFollowActionTarget {
                        track_id,
                        source_slot,
                        reason: "不存在除当前槽位外的其他乐句",
                    });
                }
                let chosen = others[pick_index % others.len()];
                Ok(FollowActionTarget::LaunchSlot { slot_index: chosen })
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipSlotSpec {
    pub name: String,
    pub length_beats: f64,
    pub looping: bool,
    pub legato: bool,
    pub launch_mode: LaunchMode,
    pub quantization_override: ClipQuantizationOverride,
    pub follow_action: Option<FollowActionSpec>,
}

impl ClipSlotSpec {
    pub fn validate(&self, time_sig: TimeSignature) -> Result<(), LaunchSpecError> {
        if !self.length_beats.is_finite() || self.length_beats <= 0.0 {
            return Err(LaunchSpecError::InvalidLoopLength {
                length_beats: self.length_beats,
            });
        }
        if let Some(action) = &self.follow_action {
            action.validate(time_sig)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LegatoPhaseResult {
    pub offset_beats: f64,
    pub wrapped_cycles: u64,
    pub preserved_phase: bool,
}

pub fn compute_legato_offset(
    source_offset_beats: f64,
    source_started_beat: f64,
    launch_beat: f64,
    target_length_beats: f64,
    target_looping: bool,
) -> Result<LegatoPhaseResult, LaunchSpecError> {
    validate_beat_position(source_offset_beats)?;
    validate_beat_position(source_started_beat)?;
    validate_beat_position(launch_beat)?;
    if !target_length_beats.is_finite() || target_length_beats <= 0.0 {
        return Err(LaunchSpecError::InvalidLoopLength {
            length_beats: target_length_beats,
        });
    }
    let delta = launch_beat - source_started_beat;
    if delta < -GRID_EPSILON {
        return Err(LaunchSpecError::InvalidBeatPosition { beats: launch_beat });
    }
    let effective_delta = if delta < 0.0 { 0.0 } else { delta };
    let continuous_phase = source_offset_beats + effective_delta;
    if !continuous_phase.is_finite() {
        return Err(LaunchSpecError::ArithmeticOverflow {
            context: "连奏相位延续计算",
        });
    }
    if target_looping {
        let cycles = (continuous_phase / target_length_beats).floor();
        let wrapped = continuous_phase - cycles * target_length_beats;
        let normalized = if wrapped.abs() <= GRID_EPSILON
            || (wrapped - target_length_beats).abs() <= GRID_EPSILON
        {
            0.0
        } else {
            wrapped
        };
        Ok(LegatoPhaseResult {
            offset_beats: normalized,
            wrapped_cycles: if cycles > 0.0 { cycles as u64 } else { 0 },
            preserved_phase: true,
        })
    } else if continuous_phase < target_length_beats {
        Ok(LegatoPhaseResult {
            offset_beats: continuous_phase,
            wrapped_cycles: 0,
            preserved_phase: true,
        })
    } else {
        Ok(LegatoPhaseResult {
            offset_beats: 0.0,
            wrapped_cycles: 0,
            preserved_phase: false,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LaunchEvent {
    QueuedLaunch {
        track_id: usize,
        slot_index: usize,
        launch_beat: f64,
        start_offset_beats: f64,
        preempted_slot: Option<usize>,
    },
    Started {
        track_id: usize,
        slot_index: usize,
        beat: f64,
        start_offset_beats: f64,
        stopped_slot: Option<usize>,
    },
    QueuedStop {
        track_id: usize,
        slot_index: usize,
        stop_beat: f64,
    },
    Stopped {
        track_id: usize,
        slot_index: usize,
        beat: f64,
    },
    Retriggered {
        track_id: usize,
        slot_index: usize,
        beat: f64,
    },
    FollowActionScheduled {
        track_id: usize,
        source_slot: usize,
        trigger_beat: f64,
        target: FollowActionTarget,
    },
    Ignored {
        track_id: usize,
        slot_index: usize,
        reason: &'static str,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackLaunchState {
    pub track_id: usize,
    pub slots: Vec<Option<ClipSlotSpec>>,
    pub states: Vec<ClipPlayState>,
    pub active_slot: Option<usize>,
    pub queued_slot: Option<usize>,
    pub repeat_held_slot: Option<usize>,
    pub repeat_interval_beats: Option<f64>,
    pub next_repeat_beat: Option<f64>,
}

impl TrackLaunchState {
    fn populated_flags(&self) -> Vec<bool> {
        self.slots.iter().map(Option::is_some).collect()
    }
}

#[derive(Debug, Clone)]
pub struct LiveLaunchEngine {
    pub global_quantization: LaunchQuantization,
    pub time_signature: TimeSignature,
    pub tempo_bpm: f64,
    tracks: BTreeMap<usize, TrackLaunchState>,
    scenes: Vec<Vec<(usize, usize)>>,
}

impl LiveLaunchEngine {
    pub fn new(
        global_quantization: LaunchQuantization,
        time_signature: TimeSignature,
        tempo_bpm: f64,
    ) -> Result<Self, LaunchSpecError> {
        if !tempo_bpm.is_finite() || tempo_bpm <= 0.0 || tempo_bpm > 999.0 {
            return Err(LaunchSpecError::InvalidTempo { bpm: tempo_bpm });
        }
        Ok(Self {
            global_quantization,
            time_signature,
            tempo_bpm,
            tracks: BTreeMap::new(),
            scenes: Vec::new(),
        })
    }

    pub fn add_track(
        &mut self,
        track_id: usize,
        slots: Vec<Option<ClipSlotSpec>>,
    ) -> Result<(), LaunchSpecError> {
        if self.tracks.contains_key(&track_id) {
            return Err(LaunchSpecError::DuplicateTrackId { track_id });
        }
        for slot in slots.iter().flatten() {
            slot.validate(self.time_signature)?;
        }
        let states = vec![ClipPlayState::Stopped; slots.len()];
        self.tracks.insert(
            track_id,
            TrackLaunchState {
                track_id,
                slots,
                states,
                active_slot: None,
                queued_slot: None,
                repeat_held_slot: None,
                repeat_interval_beats: None,
                next_repeat_beat: None,
            },
        );
        Ok(())
    }

    pub fn register_scene(
        &mut self,
        entries: Vec<(usize, usize)>,
    ) -> Result<usize, LaunchSpecError> {
        let mut seen_tracks = BTreeSet::new();
        for &(track_id, slot_index) in &entries {
            if !seen_tracks.insert(track_id) {
                return Err(LaunchSpecError::DuplicateSceneTrack { track_id });
            }
            let track = self
                .tracks
                .get(&track_id)
                .ok_or(LaunchSpecError::InvalidTrackId { track_id })?;
            if slot_index >= track.slots.len() {
                return Err(LaunchSpecError::InvalidSlotIndex {
                    track_id,
                    slot_index,
                    slot_count: track.slots.len(),
                });
            }
            if track.slots[slot_index].is_none() {
                return Err(LaunchSpecError::EmptyClipSlot {
                    track_id,
                    slot_index,
                });
            }
        }
        let scene_index = self.scenes.len();
        self.scenes.push(entries);
        Ok(scene_index)
    }

    pub fn track_state(&self, track_id: usize) -> Result<&TrackLaunchState, LaunchSpecError> {
        self.tracks
            .get(&track_id)
            .ok_or(LaunchSpecError::InvalidTrackId { track_id })
    }

    pub fn press_clip(
        &mut self,
        track_id: usize,
        slot_index: usize,
        current_beat: f64,
    ) -> Result<Vec<LaunchEvent>, LaunchSpecError> {
        validate_beat_position(current_beat)?;
        let global_quant = self.global_quantization;
        let time_sig = self.time_signature;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(LaunchSpecError::InvalidTrackId { track_id })?;
        if slot_index >= track.slots.len() {
            return Err(LaunchSpecError::InvalidSlotIndex {
                track_id,
                slot_index,
                slot_count: track.slots.len(),
            });
        }
        let slot = track.slots[slot_index]
            .as_ref()
            .ok_or(LaunchSpecError::EmptyClipSlot {
                track_id,
                slot_index,
            })?;
        let effective_quant = slot.quantization_override.resolve(global_quant);
        let launch_beat = effective_quant.next_launch_beat(current_beat, time_sig)?;

        if slot.launch_mode == LaunchMode::Toggle {
            match track.states[slot_index] {
                ClipPlayState::Playing { .. } | ClipPlayState::QueuedToLaunch { .. } => {
                    return schedule_stop(track, slot_index, launch_beat, current_beat);
                }
                ClipPlayState::Stopped | ClipPlayState::QueuedToStop { .. } => {}
            }
        }

        let start_offset_beats = if slot.legato {
            if let Some(active_idx) = track.active_slot {
                if let ClipPlayState::Playing {
                    started_at_beat,
                    start_offset_beats: src_offset,
                } = track.states[active_idx]
                {
                    compute_legato_offset(
                        src_offset,
                        started_at_beat,
                        launch_beat,
                        slot.length_beats,
                        slot.looping,
                    )?
                    .offset_beats
                } else {
                    0.0
                }
            } else {
                0.0
            }
        } else {
            0.0
        };

        let mut events = Vec::new();
        let preempted_slot =
            if let Some(prev_queued) = track.queued_slot.filter(|idx| *idx != slot_index) {
                track.states[prev_queued] = ClipPlayState::Stopped;
                Some(prev_queued)
            } else {
                None
            };

        if slot.launch_mode == LaunchMode::Repeat {
            track.repeat_held_slot = Some(slot_index);
            track.repeat_interval_beats = effective_quant.interval_beats(time_sig);
            track.next_repeat_beat = track
                .repeat_interval_beats
                .map(|interval| launch_beat + interval);
        }

        if (launch_beat - current_beat).abs() <= GRID_EPSILON {
            let stopped_slot = if let Some(prev_active) = track.active_slot {
                if prev_active != slot_index {
                    track.states[prev_active] = ClipPlayState::Stopped;
                    events.push(LaunchEvent::Stopped {
                        track_id,
                        slot_index: prev_active,
                        beat: current_beat,
                    });
                    Some(prev_active)
                } else {
                    None
                }
            } else {
                None
            };
            track.states[slot_index] = ClipPlayState::Playing {
                started_at_beat: current_beat,
                start_offset_beats,
            };
            track.active_slot = Some(slot_index);
            track.queued_slot = None;
            events.push(LaunchEvent::Started {
                track_id,
                slot_index,
                beat: current_beat,
                start_offset_beats,
                stopped_slot,
            });
        } else {
            track.states[slot_index] = ClipPlayState::QueuedToLaunch {
                launch_beat,
                start_offset_beats,
            };
            track.queued_slot = Some(slot_index);
            events.push(LaunchEvent::QueuedLaunch {
                track_id,
                slot_index,
                launch_beat,
                start_offset_beats,
                preempted_slot,
            });
        }
        Ok(events)
    }

    pub fn release_clip(
        &mut self,
        track_id: usize,
        slot_index: usize,
        current_beat: f64,
    ) -> Result<Vec<LaunchEvent>, LaunchSpecError> {
        validate_beat_position(current_beat)?;
        let global_quant = self.global_quantization;
        let time_sig = self.time_signature;
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(LaunchSpecError::InvalidTrackId { track_id })?;
        if slot_index >= track.slots.len() {
            return Err(LaunchSpecError::InvalidSlotIndex {
                track_id,
                slot_index,
                slot_count: track.slots.len(),
            });
        }
        let slot = track.slots[slot_index]
            .as_ref()
            .ok_or(LaunchSpecError::EmptyClipSlot {
                track_id,
                slot_index,
            })?;
        match slot.launch_mode {
            LaunchMode::Trigger | LaunchMode::Toggle => Ok(vec![LaunchEvent::Ignored {
                track_id,
                slot_index,
                reason: "该触发模式在松开时不执行停止",
            }]),
            LaunchMode::Gate => {
                let effective_quant = slot.quantization_override.resolve(global_quant);
                let stop_beat = effective_quant.next_launch_beat(current_beat, time_sig)?;
                schedule_stop(track, slot_index, stop_beat, current_beat)
            }
            LaunchMode::Repeat => {
                if track.repeat_held_slot == Some(slot_index) {
                    track.repeat_held_slot = None;
                    track.repeat_interval_beats = None;
                    track.next_repeat_beat = None;
                }
                let effective_quant = slot.quantization_override.resolve(global_quant);
                let stop_beat = effective_quant.next_launch_beat(current_beat, time_sig)?;
                schedule_stop(track, slot_index, stop_beat, current_beat)
            }
        }
    }

    pub fn trigger_scene(
        &mut self,
        scene_index: usize,
        current_beat: f64,
    ) -> Result<Vec<LaunchEvent>, LaunchSpecError> {
        validate_beat_position(current_beat)?;
        let entries =
            self.scenes
                .get(scene_index)
                .cloned()
                .ok_or(LaunchSpecError::InvalidSceneIndex {
                    scene_index,
                    scene_count: self.scenes.len(),
                })?;
        let mut all_events = Vec::new();
        for (track_id, slot_index) in entries {
            let mut events = self.press_clip(track_id, slot_index, current_beat)?;
            all_events.append(&mut events);
        }
        Ok(all_events)
    }

    pub fn advance_to(&mut self, target_beat: f64) -> Result<Vec<LaunchEvent>, LaunchSpecError> {
        validate_beat_position(target_beat)?;
        let mut events = Vec::new();
        for track in self.tracks.values_mut() {
            let track_id = track.track_id;
            let mut to_stop = Vec::new();
            let mut to_start = Vec::new();
            for (slot_index, state) in track.states.iter().enumerate() {
                match *state {
                    ClipPlayState::QueuedToStop { stop_beat }
                        if stop_beat <= target_beat + GRID_EPSILON =>
                    {
                        to_stop.push((slot_index, stop_beat));
                    }
                    ClipPlayState::QueuedToLaunch {
                        launch_beat,
                        start_offset_beats,
                    } if launch_beat <= target_beat + GRID_EPSILON => {
                        to_start.push((slot_index, launch_beat, start_offset_beats));
                    }
                    ClipPlayState::Stopped
                    | ClipPlayState::Playing { .. }
                    | ClipPlayState::QueuedToStop { .. }
                    | ClipPlayState::QueuedToLaunch { .. } => {}
                }
            }
            for (slot_index, stop_beat) in to_stop {
                track.states[slot_index] = ClipPlayState::Stopped;
                if track.active_slot == Some(slot_index) {
                    track.active_slot = None;
                }
                if track.repeat_held_slot == Some(slot_index) {
                    track.repeat_held_slot = None;
                    track.repeat_interval_beats = None;
                    track.next_repeat_beat = None;
                }
                events.push(LaunchEvent::Stopped {
                    track_id,
                    slot_index,
                    beat: stop_beat,
                });
            }
            for (slot_index, launch_beat, start_offset_beats) in to_start {
                let stopped_slot = if let Some(prev_active) = track.active_slot {
                    if prev_active != slot_index {
                        track.states[prev_active] = ClipPlayState::Stopped;
                        events.push(LaunchEvent::Stopped {
                            track_id,
                            slot_index: prev_active,
                            beat: launch_beat,
                        });
                        Some(prev_active)
                    } else {
                        None
                    }
                } else {
                    None
                };
                track.states[slot_index] = ClipPlayState::Playing {
                    started_at_beat: launch_beat,
                    start_offset_beats,
                };
                track.active_slot = Some(slot_index);
                if track.queued_slot == Some(slot_index) {
                    track.queued_slot = None;
                }
                events.push(LaunchEvent::Started {
                    track_id,
                    slot_index,
                    beat: launch_beat,
                    start_offset_beats,
                    stopped_slot,
                });
            }
            if let (Some(slot_index), Some(interval), Some(mut next_beat)) = (
                track.repeat_held_slot,
                track.repeat_interval_beats,
                track.next_repeat_beat,
            ) && interval > 0.0
                && matches!(track.states[slot_index], ClipPlayState::Playing { .. })
            {
                while next_beat <= target_beat + GRID_EPSILON {
                    track.states[slot_index] = ClipPlayState::Playing {
                        started_at_beat: next_beat,
                        start_offset_beats: 0.0,
                    };
                    events.push(LaunchEvent::Retriggered {
                        track_id,
                        slot_index,
                        beat: next_beat,
                    });
                    next_beat += interval;
                }
                track.next_repeat_beat = Some(next_beat);
            }
        }
        Ok(events)
    }

    pub fn evaluate_follow_action(
        &mut self,
        track_id: usize,
        slot_index: usize,
        current_beat: f64,
        roll_percent: u8,
        pick_index: usize,
    ) -> Result<Vec<LaunchEvent>, LaunchSpecError> {
        validate_beat_position(current_beat)?;
        let time_sig = self.time_signature;
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(LaunchSpecError::InvalidTrackId { track_id })?;
        if slot_index >= track.slots.len() {
            return Err(LaunchSpecError::InvalidSlotIndex {
                track_id,
                slot_index,
                slot_count: track.slots.len(),
            });
        }
        let slot = track.slots[slot_index]
            .as_ref()
            .ok_or(LaunchSpecError::EmptyClipSlot {
                track_id,
                slot_index,
            })?;
        let Some(action_spec) = slot.follow_action else {
            return Ok(vec![LaunchEvent::Ignored {
                track_id,
                slot_index,
                reason: "当前乐句未配置后续动作",
            }]);
        };
        action_spec.validate(time_sig)?;
        let duration = action_spec.total_duration_beats(time_sig)?;
        let chosen = action_spec.select_action(roll_percent)?;
        let flags = track.populated_flags();
        let target =
            action_spec.resolve_target_slot(track_id, slot_index, &flags, chosen, pick_index)?;
        let trigger_beat = current_beat + duration;
        let mut events = vec![LaunchEvent::FollowActionScheduled {
            track_id,
            source_slot: slot_index,
            trigger_beat,
            target,
        }];
        match target {
            FollowActionTarget::NoOp => {}
            FollowActionTarget::StopTrack => {
                if let Some(track_mut) = self.tracks.get_mut(&track_id)
                    && let Some(active_idx) = track_mut.active_slot
                {
                    let mut stop_events =
                        schedule_stop(track_mut, active_idx, trigger_beat, current_beat)?;
                    events.append(&mut stop_events);
                }
            }
            FollowActionTarget::LaunchSlot {
                slot_index: next_slot,
            } => {
                if let Some(track_mut) = self.tracks.get_mut(&track_id) {
                    track_mut.states[next_slot] = ClipPlayState::QueuedToLaunch {
                        launch_beat: trigger_beat,
                        start_offset_beats: 0.0,
                    };
                    track_mut.queued_slot = Some(next_slot);
                    events.push(LaunchEvent::QueuedLaunch {
                        track_id,
                        slot_index: next_slot,
                        launch_beat: trigger_beat,
                        start_offset_beats: 0.0,
                        preempted_slot: None,
                    });
                }
            }
        }
        Ok(events)
    }
}

fn validate_beat_position(beats: f64) -> Result<(), LaunchSpecError> {
    if !beats.is_finite() || beats < 0.0 {
        return Err(LaunchSpecError::InvalidBeatPosition { beats });
    }
    Ok(())
}

fn schedule_stop(
    track: &mut TrackLaunchState,
    slot_index: usize,
    stop_beat: f64,
    current_beat: f64,
) -> Result<Vec<LaunchEvent>, LaunchSpecError> {
    let track_id = track.track_id;
    match track.states[slot_index] {
        ClipPlayState::Stopped => Ok(vec![LaunchEvent::Ignored {
            track_id,
            slot_index,
            reason: "乐句已处于停止状态",
        }]),
        ClipPlayState::QueuedToLaunch { .. } => {
            track.states[slot_index] = ClipPlayState::Stopped;
            if track.queued_slot == Some(slot_index) {
                track.queued_slot = None;
            }
            Ok(vec![LaunchEvent::Stopped {
                track_id,
                slot_index,
                beat: current_beat,
            }])
        }
        ClipPlayState::Playing { .. } | ClipPlayState::QueuedToStop { .. } => {
            if (stop_beat - current_beat).abs() <= GRID_EPSILON {
                track.states[slot_index] = ClipPlayState::Stopped;
                if track.active_slot == Some(slot_index) {
                    track.active_slot = None;
                }
                Ok(vec![LaunchEvent::Stopped {
                    track_id,
                    slot_index,
                    beat: current_beat,
                }])
            } else {
                track.states[slot_index] = ClipPlayState::QueuedToStop { stop_beat };
                Ok(vec![LaunchEvent::QueuedStop {
                    track_id,
                    slot_index,
                    stop_beat,
                }])
            }
        }
    }
}

#[cfg(test)]
mod tests;
