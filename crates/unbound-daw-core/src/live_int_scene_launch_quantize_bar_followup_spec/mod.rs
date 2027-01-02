use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaunchQuantize {
    None,
    OneBeat,
    OneBar,
    FourBars,
}

impl LaunchQuantize {
    pub fn step_beats(self, beats_per_bar: f64) -> Option<f64> {
        match self {
            LaunchQuantize::None => None,
            LaunchQuantize::OneBeat => Some(1.0),
            LaunchQuantize::OneBar => Some(beats_per_bar),
            LaunchQuantize::FourBars => Some(beats_per_bar * 4.0),
        }
    }

    pub fn is_immediate(self) -> bool {
        matches!(self, LaunchQuantize::None)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            LaunchQuantize::None => "无量化",
            LaunchQuantize::OneBeat => "1拍",
            LaunchQuantize::OneBar => "1小节",
            LaunchQuantize::FourBars => "4小节",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u32,
    pub denominator: u32,
}

impl TimeSignature {
    pub fn new(numerator: u32, denominator: u32) -> Result<Self, LaunchSpecError> {
        let valid_den = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_den {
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

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn beats_per_bar(self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FollowActionKind {
    NoAction,
    StopSlot,
    PlayAgain,
    PreviousClip,
    NextClip,
    FirstClip,
    LastClip,
    AnyClip,
    OtherClip,
    JumpToSlot(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FollowActionRule {
    pub primary: FollowActionKind,
    pub primary_weight: u32,
    pub secondary: FollowActionKind,
    pub secondary_weight: u32,
    pub delay_beats: f64,
    pub enabled: bool,
}

impl FollowActionRule {
    pub fn disabled() -> Self {
        Self {
            primary: FollowActionKind::NoAction,
            primary_weight: 0,
            secondary: FollowActionKind::NoAction,
            secondary_weight: 0,
            delay_beats: 0.0,
            enabled: false,
        }
    }

    pub fn single(action: FollowActionKind, delay_beats: f64) -> Result<Self, LaunchSpecError> {
        let rule = Self {
            primary: action,
            primary_weight: 100,
            secondary: FollowActionKind::NoAction,
            secondary_weight: 0,
            delay_beats,
            enabled: true,
        };
        rule.validate()?;
        Ok(rule)
    }

    pub fn weighted(
        primary: FollowActionKind,
        primary_weight: u32,
        secondary: FollowActionKind,
        secondary_weight: u32,
        delay_beats: f64,
    ) -> Result<Self, LaunchSpecError> {
        let rule = Self {
            primary,
            primary_weight,
            secondary,
            secondary_weight,
            delay_beats,
            enabled: true,
        };
        rule.validate()?;
        Ok(rule)
    }

    pub fn validate(&self) -> Result<(), LaunchSpecError> {
        if !self.delay_beats.is_finite() || self.delay_beats < 0.0 {
            return Err(LaunchSpecError::InvalidFollowActionDelay {
                value: self.delay_beats,
            });
        }
        if self.enabled {
            let total = self.primary_weight.checked_add(self.secondary_weight);
            match total {
                Some(sum) if sum > 0 => {}
                _ => return Err(LaunchSpecError::InvalidFollowActionWeight),
            }
        }
        Ok(())
    }

    pub fn select_action(&self, seed: u64) -> Result<FollowActionKind, LaunchSpecError> {
        self.validate()?;
        if !self.enabled {
            return Ok(FollowActionKind::NoAction);
        }
        let total = u64::from(self.primary_weight) + u64::from(self.secondary_weight);
        if total == 0 {
            return Err(LaunchSpecError::InvalidFollowActionWeight);
        }
        let mixed = splitmix64(seed);
        let roll = mixed % total;
        if roll < u64::from(self.primary_weight) {
            Ok(self.primary)
        } else {
            Ok(self.secondary)
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClipSlotSpec {
    pub track_id: u32,
    pub slot_index: usize,
    pub name: String,
    pub length_beats: f64,
    pub looping: bool,
    pub local_quantize: Option<LaunchQuantize>,
    pub legato: bool,
    pub launch_mode: LaunchMode,
    pub follow_action: FollowActionRule,
}

impl ClipSlotSpec {
    pub fn validate(&self) -> Result<(), LaunchSpecError> {
        if !self.length_beats.is_finite() || self.length_beats <= 0.0 {
            return Err(LaunchSpecError::InvalidClipLength {
                value: self.length_beats,
            });
        }
        self.follow_action.validate()?;
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneSpec {
    pub scene_index: usize,
    pub name: String,
    pub local_quantize: Option<LaunchQuantize>,
    pub stop_unassigned_tracks: bool,
    pub tempo_override_bpm: Option<f64>,
}

impl SceneSpec {
    pub fn validate(&self) -> Result<(), LaunchSpecError> {
        if let Some(bpm) = self.tempo_override_bpm
            && (!bpm.is_finite() || !(20.0..=999.0).contains(&bpm))
        {
            return Err(LaunchSpecError::InvalidTempoBpm { value: bpm });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveClipState {
    pub track_id: u32,
    pub slot_index: usize,
    pub started_at_beat: f64,
    pub phase_offset_beats: f64,
    pub length_beats: f64,
    pub looping: bool,
    pub next_follow_at_beat: Option<f64>,
}

impl ActiveClipState {
    pub fn position_at(&self, beat: f64) -> f64 {
        let elapsed = (beat - self.started_at_beat).max(0.0);
        let raw = self.phase_offset_beats + elapsed;
        if self.looping && self.length_beats > 0.0 {
            raw.rem_euclid(self.length_beats)
        } else {
            raw.min(self.length_beats)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FollowResolution {
    NoChange,
    StopTrack,
    LaunchSlot(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScheduledEventKind {
    LaunchClip {
        track_id: u32,
        slot_index: usize,
        start_offset_beats: f64,
        legato_applied: bool,
        quantize_used: LaunchQuantize,
    },
    StopTrack {
        track_id: u32,
        quantize_used: LaunchQuantize,
    },
    FollowActionTrigger {
        track_id: u32,
        source_slot: usize,
        action: FollowActionKind,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ScheduledEvent {
    pub event_id: u64,
    pub execute_at_beat: f64,
    pub kind: ScheduledEventKind,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LaunchScheduleReport {
    pub executed_events: Vec<ScheduledEvent>,
    pub launched_clips: Vec<(u32, usize, f64)>,
    pub stopped_tracks: BTreeSet<u32>,
    pub follow_actions_resolved: Vec<(u32, usize, FollowActionKind)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LaunchSpecError {
    InvalidTimeSignature {
        numerator: u32,
        denominator: u32,
    },
    InvalidBeatPosition {
        value: f64,
    },
    InvalidClipLength {
        value: f64,
    },
    InvalidFollowActionDelay {
        value: f64,
    },
    InvalidFollowActionWeight,
    InvalidTempoBpm {
        value: f64,
    },
    TrackNotFound {
        track_id: u32,
    },
    SlotNotFound {
        track_id: u32,
        slot_index: usize,
    },
    SceneNotFound {
        scene_index: usize,
    },
    EmptyTrack {
        track_id: u32,
    },
    TargetSlotOutOfRange {
        track_id: u32,
        target_slot: usize,
        slot_count: usize,
    },
    DuplicateTrack {
        track_id: u32,
    },
    DuplicateSlot {
        track_id: u32,
        slot_index: usize,
    },
    DuplicateScene {
        scene_index: usize,
    },
    ZeroStepSize,
}

impl fmt::Display for LaunchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LaunchSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "无效拍号：{numerator}/{denominator}"),
            LaunchSpecError::InvalidBeatPosition { value } => {
                write!(f, "无效拍位：{value}，必须为有限非负数")
            }
            LaunchSpecError::InvalidClipLength { value } => {
                write!(f, "无效片段长度：{value}，必须为有限正数")
            }
            LaunchSpecError::InvalidFollowActionDelay { value } => {
                write!(f, "无效后续动作延迟拍数：{value}，必须为有限非负数")
            }
            LaunchSpecError::InvalidFollowActionWeight => {
                write!(f, "后续动作权重之和必须为正整数")
            }
            LaunchSpecError::InvalidTempoBpm { value } => {
                write!(f, "无效速度 BPM：{value}，有效范围为 20 至 999")
            }
            LaunchSpecError::TrackNotFound { track_id } => {
                write!(f, "未找到轨道：{track_id}")
            }
            LaunchSpecError::SlotNotFound {
                track_id,
                slot_index,
            } => write!(f, "轨道 {track_id} 未找到槽位 {slot_index}"),
            LaunchSpecError::SceneNotFound { scene_index } => {
                write!(f, "未找到场景：{scene_index}")
            }
            LaunchSpecError::EmptyTrack { track_id } => {
                write!(f, "轨道 {track_id} 没有任何片段槽位")
            }
            LaunchSpecError::TargetSlotOutOfRange {
                track_id,
                target_slot,
                slot_count,
            } => write!(
                f,
                "轨道 {track_id} 目标槽位 {target_slot} 超出可用槽位范围（总数 {slot_count}）"
            ),
            LaunchSpecError::DuplicateTrack { track_id } => {
                write!(f, "轨道 {track_id} 已存在")
            }
            LaunchSpecError::DuplicateSlot {
                track_id,
                slot_index,
            } => write!(f, "轨道 {track_id} 的槽位 {slot_index} 已存在"),
            LaunchSpecError::DuplicateScene { scene_index } => {
                write!(f, "场景 {scene_index} 已存在")
            }
            LaunchSpecError::ZeroStepSize => write!(f, "量化网格步长不能为零"),
        }
    }
}

impl std::error::Error for LaunchSpecError {}

pub fn resolve_effective_quantize(
    global: LaunchQuantize,
    local: Option<LaunchQuantize>,
) -> LaunchQuantize {
    match local {
        Some(q) => q,
        None => global,
    }
}

pub fn next_launch_beat(
    current_beat: f64,
    quantize: LaunchQuantize,
    time_signature: TimeSignature,
    epsilon: f64,
) -> Result<f64, LaunchSpecError> {
    if !current_beat.is_finite() || current_beat < 0.0 {
        return Err(LaunchSpecError::InvalidBeatPosition {
            value: current_beat,
        });
    }
    let eps = if epsilon.is_finite() && epsilon >= 0.0 {
        epsilon
    } else {
        1.0e-9
    };
    let step = match quantize.step_beats(time_signature.beats_per_bar()) {
        Some(s) => s,
        None => return Ok(current_beat),
    };
    if !step.is_finite() || step <= 0.0 {
        return Err(LaunchSpecError::ZeroStepSize);
    }
    let quotient = current_beat / step;
    let nearest = quotient.round();
    if (current_beat - nearest * step).abs() <= eps {
        Ok((nearest * step).max(0.0))
    } else {
        Ok(quotient.ceil() * step)
    }
}

fn splitmix64(input: u64) -> u64 {
    let mut z = input.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

#[derive(Clone, Debug)]
pub struct SessionMatrixScheduler {
    global_quantize: LaunchQuantize,
    time_signature: TimeSignature,
    current_beat: f64,
    tracks: BTreeMap<u32, BTreeMap<usize, ClipSlotSpec>>,
    scenes: BTreeMap<usize, SceneSpec>,
    active_clips: BTreeMap<u32, ActiveClipState>,
    pending_events: Vec<ScheduledEvent>,
    next_event_id: u64,
    follow_seed: u64,
    follow_step_counter: u64,
    epsilon: f64,
}

impl SessionMatrixScheduler {
    pub fn new(
        global_quantize: LaunchQuantize,
        time_signature: TimeSignature,
        follow_seed: u64,
    ) -> Result<Self, LaunchSpecError> {
        let valid = TimeSignature::new(time_signature.numerator, time_signature.denominator)?;
        Ok(Self {
            global_quantize,
            time_signature: valid,
            current_beat: 0.0,
            tracks: BTreeMap::new(),
            scenes: BTreeMap::new(),
            active_clips: BTreeMap::new(),
            pending_events: Vec::new(),
            next_event_id: 1,
            follow_seed,
            follow_step_counter: 0,
            epsilon: 1.0e-9,
        })
    }

    pub fn global_quantize(&self) -> LaunchQuantize {
        self.global_quantize
    }

    pub fn set_global_quantize(&mut self, quantize: LaunchQuantize) {
        self.global_quantize = quantize;
    }

    pub fn time_signature(&self) -> TimeSignature {
        self.time_signature
    }

    pub fn set_time_signature(
        &mut self,
        time_signature: TimeSignature,
    ) -> Result<(), LaunchSpecError> {
        self.time_signature =
            TimeSignature::new(time_signature.numerator, time_signature.denominator)?;
        Ok(())
    }

    pub fn current_beat(&self) -> f64 {
        self.current_beat
    }

    pub fn pending_count(&self) -> usize {
        self.pending_events.len()
    }

    pub fn active_clip(&self, track_id: u32) -> Option<&ActiveClipState> {
        self.active_clips.get(&track_id)
    }

    pub fn register_track(&mut self, track_id: u32) -> Result<(), LaunchSpecError> {
        if self.tracks.contains_key(&track_id) {
            return Err(LaunchSpecError::DuplicateTrack { track_id });
        }
        self.tracks.insert(track_id, BTreeMap::new());
        Ok(())
    }

    pub fn register_clip(&mut self, spec: ClipSlotSpec) -> Result<(), LaunchSpecError> {
        spec.validate()?;
        let slots = self.tracks.entry(spec.track_id).or_default();
        if slots.contains_key(&spec.slot_index) {
            return Err(LaunchSpecError::DuplicateSlot {
                track_id: spec.track_id,
                slot_index: spec.slot_index,
            });
        }
        slots.insert(spec.slot_index, spec);
        Ok(())
    }

    pub fn register_scene(&mut self, scene: SceneSpec) -> Result<(), LaunchSpecError> {
        scene.validate()?;
        if self.scenes.contains_key(&scene.scene_index) {
            return Err(LaunchSpecError::DuplicateScene {
                scene_index: scene.scene_index,
            });
        }
        self.scenes.insert(scene.scene_index, scene);
        Ok(())
    }

    pub fn compute_legato_offset(
        &self,
        track_id: u32,
        target_length_beats: f64,
        execute_at_beat: f64,
        target_legato: bool,
    ) -> (f64, bool) {
        if !target_legato || target_length_beats <= 0.0 || !target_length_beats.is_finite() {
            return (0.0, false);
        }
        match self.active_clips.get(&track_id) {
            Some(active) => {
                let pos = active.position_at(execute_at_beat);
                (pos.rem_euclid(target_length_beats), true)
            }
            None => (0.0, false),
        }
    }

    pub fn launch_clip(
        &mut self,
        track_id: u32,
        slot_index: usize,
    ) -> Result<ScheduledEvent, LaunchSpecError> {
        let spec = self.get_clip_spec(track_id, slot_index)?.clone();
        let eff_q = resolve_effective_quantize(self.global_quantize, spec.local_quantize);
        let execute_at =
            next_launch_beat(self.current_beat, eff_q, self.time_signature, self.epsilon)?;
        self.schedule_clip_launch_at(&spec, eff_q, execute_at)
    }

    pub fn stop_track(&mut self, track_id: u32) -> Result<ScheduledEvent, LaunchSpecError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(LaunchSpecError::TrackNotFound { track_id });
        }
        let execute_at = next_launch_beat(
            self.current_beat,
            self.global_quantize,
            self.time_signature,
            self.epsilon,
        )?;
        let event = self.push_event(
            execute_at,
            ScheduledEventKind::StopTrack {
                track_id,
                quantize_used: self.global_quantize,
            },
        );
        Ok(event)
    }

    pub fn launch_scene(
        &mut self,
        scene_index: usize,
    ) -> Result<Vec<ScheduledEvent>, LaunchSpecError> {
        let scene = match self.scenes.get(&scene_index) {
            Some(s) => s.clone(),
            None => return Err(LaunchSpecError::SceneNotFound { scene_index }),
        };
        let scene_q = resolve_effective_quantize(self.global_quantize, scene.local_quantize);
        let track_ids: Vec<u32> = self.tracks.keys().copied().collect();
        let mut scheduled = Vec::new();
        for track_id in track_ids {
            let slot_opt = self
                .tracks
                .get(&track_id)
                .and_then(|slots| slots.get(&scene_index))
                .cloned();
            match slot_opt {
                Some(spec) => {
                    let eff_q = match spec.local_quantize {
                        Some(local_q) => local_q,
                        None => scene_q,
                    };
                    let execute_at = next_launch_beat(
                        self.current_beat,
                        eff_q,
                        self.time_signature,
                        self.epsilon,
                    )?;
                    let event = self.schedule_clip_launch_at(&spec, eff_q, execute_at)?;
                    scheduled.push(event);
                }
                None if scene.stop_unassigned_tracks => {
                    let execute_at = next_launch_beat(
                        self.current_beat,
                        scene_q,
                        self.time_signature,
                        self.epsilon,
                    )?;
                    let event = self.push_event(
                        execute_at,
                        ScheduledEventKind::StopTrack {
                            track_id,
                            quantize_used: scene_q,
                        },
                    );
                    scheduled.push(event);
                }
                None => {}
            }
        }
        Ok(scheduled)
    }

    pub fn resolve_follow_target(
        &self,
        track_id: u32,
        source_slot: usize,
        action: FollowActionKind,
        seed: u64,
    ) -> Result<FollowResolution, LaunchSpecError> {
        let slots = match self.tracks.get(&track_id) {
            Some(s) => s,
            None => return Err(LaunchSpecError::TrackNotFound { track_id }),
        };
        if slots.is_empty() {
            return Err(LaunchSpecError::EmptyTrack { track_id });
        }
        let keys: Vec<usize> = slots.keys().copied().collect();
        let count = keys.len();
        let source_pos = keys.iter().position(|k| *k == source_slot);
        match action {
            FollowActionKind::NoAction => Ok(FollowResolution::NoChange),
            FollowActionKind::StopSlot => Ok(FollowResolution::StopTrack),
            FollowActionKind::PlayAgain => Ok(FollowResolution::LaunchSlot(source_slot)),
            FollowActionKind::FirstClip => Ok(FollowResolution::LaunchSlot(keys[0])),
            FollowActionKind::LastClip => Ok(FollowResolution::LaunchSlot(keys[count - 1])),
            FollowActionKind::NextClip => match source_pos {
                Some(idx) => {
                    let next_idx = (idx + 1) % count;
                    Ok(FollowResolution::LaunchSlot(keys[next_idx]))
                }
                None => Err(LaunchSpecError::SlotNotFound {
                    track_id,
                    slot_index: source_slot,
                }),
            },
            FollowActionKind::PreviousClip => match source_pos {
                Some(idx) => {
                    let prev_idx = if idx == 0 { count - 1 } else { idx - 1 };
                    Ok(FollowResolution::LaunchSlot(keys[prev_idx]))
                }
                None => Err(LaunchSpecError::SlotNotFound {
                    track_id,
                    slot_index: source_slot,
                }),
            },
            FollowActionKind::AnyClip => {
                let pick = (splitmix64(seed) as usize) % count;
                Ok(FollowResolution::LaunchSlot(keys[pick]))
            }
            FollowActionKind::OtherClip => {
                let others: Vec<usize> =
                    keys.iter().copied().filter(|k| *k != source_slot).collect();
                if others.is_empty() {
                    Ok(FollowResolution::NoChange)
                } else {
                    let pick = (splitmix64(seed) as usize) % others.len();
                    Ok(FollowResolution::LaunchSlot(others[pick]))
                }
            }
            FollowActionKind::JumpToSlot(target_slot) => {
                if slots.contains_key(&target_slot) {
                    Ok(FollowResolution::LaunchSlot(target_slot))
                } else {
                    Err(LaunchSpecError::TargetSlotOutOfRange {
                        track_id,
                        target_slot,
                        slot_count: count,
                    })
                }
            }
        }
    }

    pub fn advance_to(
        &mut self,
        target_beat: f64,
    ) -> Result<LaunchScheduleReport, LaunchSpecError> {
        if !target_beat.is_finite() || target_beat < self.current_beat {
            return Err(LaunchSpecError::InvalidBeatPosition { value: target_beat });
        }
        let mut report = LaunchScheduleReport::default();
        loop {
            self.sort_pending();
            let next_due = match self.pending_events.first() {
                Some(ev) if ev.execute_at_beat <= target_beat + self.epsilon => {
                    self.pending_events.remove(0)
                }
                _ => break,
            };
            self.current_beat = next_due.execute_at_beat.max(self.current_beat);
            self.execute_event(next_due, &mut report)?;
        }
        self.current_beat = target_beat;
        Ok(report)
    }

    fn execute_event(
        &mut self,
        event: ScheduledEvent,
        report: &mut LaunchScheduleReport,
    ) -> Result<(), LaunchSpecError> {
        match event.kind.clone() {
            ScheduledEventKind::LaunchClip {
                track_id,
                slot_index,
                start_offset_beats,
                legato_applied: _,
                quantize_used: _,
            } => {
                let spec = self.get_clip_spec(track_id, slot_index)?.clone();
                self.cancel_pending_follow_for_track(track_id);
                let next_follow_at_beat = if spec.follow_action.enabled {
                    let delay = if spec.follow_action.delay_beats > 0.0 {
                        spec.follow_action.delay_beats
                    } else {
                        spec.length_beats
                    };
                    Some(event.execute_at_beat + delay)
                } else {
                    None
                };
                self.active_clips.insert(
                    track_id,
                    ActiveClipState {
                        track_id,
                        slot_index,
                        started_at_beat: event.execute_at_beat,
                        phase_offset_beats: start_offset_beats,
                        length_beats: spec.length_beats,
                        looping: spec.looping,
                        next_follow_at_beat,
                    },
                );
                report
                    .launched_clips
                    .push((track_id, slot_index, start_offset_beats));
                if let Some(follow_beat) = next_follow_at_beat {
                    let seed = self.next_deterministic_seed();
                    let action = spec.follow_action.select_action(seed)?;
                    if action != FollowActionKind::NoAction {
                        self.push_event(
                            follow_beat,
                            ScheduledEventKind::FollowActionTrigger {
                                track_id,
                                source_slot: slot_index,
                                action,
                            },
                        );
                    }
                }
            }
            ScheduledEventKind::StopTrack {
                track_id,
                quantize_used: _,
            } => {
                self.active_clips.remove(&track_id);
                self.cancel_pending_follow_for_track(track_id);
                report.stopped_tracks.insert(track_id);
            }
            ScheduledEventKind::FollowActionTrigger {
                track_id,
                source_slot,
                action,
            } => {
                let still_same_clip = match self.active_clips.get(&track_id) {
                    Some(active) => active.slot_index == source_slot,
                    None => false,
                };
                if still_same_clip {
                    let seed = self.next_deterministic_seed();
                    let resolution =
                        self.resolve_follow_target(track_id, source_slot, action, seed)?;
                    report
                        .follow_actions_resolved
                        .push((track_id, source_slot, action));
                    match resolution {
                        FollowResolution::NoChange => {}
                        FollowResolution::StopTrack => {
                            self.active_clips.remove(&track_id);
                            self.cancel_pending_follow_for_track(track_id);
                            report.stopped_tracks.insert(track_id);
                        }
                        FollowResolution::LaunchSlot(target_slot) => {
                            let target_spec = self.get_clip_spec(track_id, target_slot)?.clone();
                            let (offset, legato_applied) = self.compute_legato_offset(
                                track_id,
                                target_spec.length_beats,
                                event.execute_at_beat,
                                target_spec.legato,
                            );
                            self.push_event(
                                event.execute_at_beat,
                                ScheduledEventKind::LaunchClip {
                                    track_id,
                                    slot_index: target_slot,
                                    start_offset_beats: offset,
                                    legato_applied,
                                    quantize_used: LaunchQuantize::None,
                                },
                            );
                        }
                    }
                }
            }
        }
        report.executed_events.push(event);
        Ok(())
    }

    fn schedule_clip_launch_at(
        &mut self,
        spec: &ClipSlotSpec,
        quantize_used: LaunchQuantize,
        execute_at_beat: f64,
    ) -> Result<ScheduledEvent, LaunchSpecError> {
        let (start_offset_beats, legato_applied) = self.compute_legato_offset(
            spec.track_id,
            spec.length_beats,
            execute_at_beat,
            spec.legato,
        );
        let event = self.push_event(
            execute_at_beat,
            ScheduledEventKind::LaunchClip {
                track_id: spec.track_id,
                slot_index: spec.slot_index,
                start_offset_beats,
                legato_applied,
                quantize_used,
            },
        );
        Ok(event)
    }

    fn get_clip_spec(
        &self,
        track_id: u32,
        slot_index: usize,
    ) -> Result<&ClipSlotSpec, LaunchSpecError> {
        let slots = match self.tracks.get(&track_id) {
            Some(s) => s,
            None => return Err(LaunchSpecError::TrackNotFound { track_id }),
        };
        match slots.get(&slot_index) {
            Some(c) => Ok(c),
            None => Err(LaunchSpecError::SlotNotFound {
                track_id,
                slot_index,
            }),
        }
    }

    fn cancel_pending_follow_for_track(&mut self, track_id: u32) {
        self.pending_events.retain(|ev| match &ev.kind {
            ScheduledEventKind::FollowActionTrigger {
                track_id: ev_track, ..
            } => *ev_track != track_id,
            _ => true,
        });
    }

    fn next_deterministic_seed(&mut self) -> u64 {
        let seed = self
            .follow_seed
            .wrapping_add(self.follow_step_counter.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        self.follow_step_counter = self.follow_step_counter.wrapping_add(1);
        seed
    }

    fn push_event(&mut self, execute_at_beat: f64, kind: ScheduledEventKind) -> ScheduledEvent {
        let event = ScheduledEvent {
            event_id: self.next_event_id,
            execute_at_beat,
            kind,
        };
        self.next_event_id = self.next_event_id.wrapping_add(1);
        self.pending_events.push(event.clone());
        event
    }

    fn sort_pending(&mut self) {
        self.pending_events.sort_by(|a, b| {
            let cmp = a.execute_at_beat.total_cmp(&b.execute_at_beat);
            if cmp == std::cmp::Ordering::Equal {
                a.event_id.cmp(&b.event_id)
            } else {
                cmp
            }
        });
    }
}

#[cfg(test)]
mod tests;
