use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PedalZone {
    Up,
    HalfPedal,
    Down,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum RetriggerMode {
    Ignore,
    CatchRecentlyReleased,
    FullResustain,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SamePitchStealPolicy {
    CrossfadeSteal,
    FastReleaseSteal,
    AllowOverlap,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum StuckNoteGuardPolicy {
    ReleaseOnThresholdDrop,
    ReleaseAfterMaxHold,
    StrictBoth,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum VoiceState {
    KeyHeld,
    SustainedByPedal,
    HalfPedalDamping,
    ReleasingTail,
    StealFading,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ReleaseReason {
    KeyOffPedalUp,
    PedalReleased,
    HalfPedalDamped,
    HalfPedalTimeout,
    MaxSustainHoldTimeout,
    SamePitchRetriggerSteal,
    PolyphonyLimitSteal,
    AllNotesOffPanic,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct NoteKey {
    pub channel: u8,
    pub pitch: u8,
}

impl NoteKey {
    pub fn new(channel: u8, pitch: u8) -> Result<Self, SustainSpecError> {
        validate_channel(channel)?;
        validate_pitch(pitch)?;
        Ok(Self { channel, pitch })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SustainPedalSpecConfig {
    pub half_pedal_low: u8,
    pub sustain_on_threshold: u8,
    pub hysteresis_margin: u8,
    pub retrigger_catch_window_ticks: u64,
    pub max_sustain_hold_ticks: u64,
    pub max_half_pedal_ticks: u64,
    pub steal_fade_ticks: u64,
    pub max_same_pitch_voices: usize,
    pub max_active_voices: usize,
    pub retrigger_mode: RetriggerMode,
    pub same_pitch_policy: SamePitchStealPolicy,
    pub stuck_note_policy: StuckNoteGuardPolicy,
}

impl Default for SustainPedalSpecConfig {
    fn default() -> Self {
        Self {
            half_pedal_low: 32,
            sustain_on_threshold: 64,
            hysteresis_margin: 4,
            retrigger_catch_window_ticks: 120,
            max_sustain_hold_ticks: 48_000,
            max_half_pedal_ticks: 2_400,
            steal_fade_ticks: 4,
            max_same_pitch_voices: 2,
            max_active_voices: 64,
            retrigger_mode: RetriggerMode::CatchRecentlyReleased,
            same_pitch_policy: SamePitchStealPolicy::CrossfadeSteal,
            stuck_note_policy: StuckNoteGuardPolicy::StrictBoth,
        }
    }
}

impl SustainPedalSpecConfig {
    pub fn validate(&self) -> Result<(), SustainSpecError> {
        if self.half_pedal_low == 0
            || self.sustain_on_threshold > 127
            || self.half_pedal_low >= self.sustain_on_threshold
        {
            return Err(SustainSpecError::InvalidThresholdOrder {
                low: self.half_pedal_low,
                high: self.sustain_on_threshold,
            });
        }
        let max_gap = self
            .sustain_on_threshold
            .saturating_sub(self.half_pedal_low);
        if self.hysteresis_margin >= self.half_pedal_low
            || self.hysteresis_margin.saturating_mul(2) >= max_gap
        {
            return Err(SustainSpecError::InvalidHysteresis {
                margin: self.hysteresis_margin,
                low: self.half_pedal_low,
                high: self.sustain_on_threshold,
            });
        }
        if self.retrigger_catch_window_ticks == 0 || self.retrigger_catch_window_ticks > 10_000 {
            return Err(SustainSpecError::InvalidWindowConfig {
                detail: "重触发捕获窗口必须在 1 至 10000 tick 之间",
            });
        }
        if self.max_sustain_hold_ticks <= self.retrigger_catch_window_ticks {
            return Err(SustainSpecError::InvalidWindowConfig {
                detail: "最大延音保持时长必须大于重触发捕获窗口",
            });
        }
        if self.max_half_pedal_ticks == 0 {
            return Err(SustainSpecError::InvalidWindowConfig {
                detail: "半踏最大停留时长必须大于 0",
            });
        }
        if self.steal_fade_ticks == 0 {
            return Err(SustainSpecError::InvalidWindowConfig {
                detail: "同音高窃取淡出时长必须大于 0",
            });
        }
        if self.max_same_pitch_voices == 0 || self.max_same_pitch_voices > 8 {
            return Err(SustainSpecError::InvalidVoiceLimit {
                field: "同音高最大声部数",
                value: self.max_same_pitch_voices,
            });
        }
        if self.max_active_voices == 0 || self.max_active_voices > 256 {
            return Err(SustainSpecError::InvalidVoiceLimit {
                field: "全局最大活跃声部数",
                value: self.max_active_voices,
            });
        }
        if self.max_same_pitch_voices > self.max_active_voices {
            return Err(SustainSpecError::InvalidVoiceLimit {
                field: "同音高最大声部数超过全局上限",
                value: self.max_same_pitch_voices,
            });
        }
        Ok(())
    }

    pub fn classify_cc64(&self, cc_value: u8, current_zone: PedalZone) -> PedalZone {
        let low_rise = self.half_pedal_low.saturating_add(self.hysteresis_margin);
        let low_fall = self.half_pedal_low.saturating_sub(self.hysteresis_margin);
        let high_rise = self
            .sustain_on_threshold
            .saturating_add(self.hysteresis_margin);
        let high_fall = self
            .sustain_on_threshold
            .saturating_sub(self.hysteresis_margin);

        match current_zone {
            PedalZone::Up => {
                if cc_value >= self.sustain_on_threshold {
                    PedalZone::Down
                } else if cc_value >= low_rise {
                    PedalZone::HalfPedal
                } else {
                    PedalZone::Up
                }
            }
            PedalZone::HalfPedal => {
                if cc_value >= high_rise {
                    PedalZone::Down
                } else if cc_value < low_fall {
                    PedalZone::Up
                } else {
                    PedalZone::HalfPedal
                }
            }
            PedalZone::Down => {
                if cc_value < low_fall {
                    PedalZone::Up
                } else if cc_value < high_fall {
                    PedalZone::HalfPedal
                } else {
                    PedalZone::Down
                }
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SustainSpecError {
    InvalidThresholdOrder { low: u8, high: u8 },
    InvalidHysteresis { margin: u8, low: u8, high: u8 },
    InvalidChannel(u8),
    InvalidPitch(u8),
    InvalidVelocity(u8),
    InvalidCcValue(u8),
    InvalidTickOrder { current: u64, incoming: u64 },
    InvalidWindowConfig { detail: &'static str },
    InvalidVoiceLimit { field: &'static str, value: usize },
}

impl fmt::Display for SustainSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidThresholdOrder { low, high } => {
                write!(
                    f,
                    "踏板阈值顺序无效：半踏下阈值为 {}，延音触发阈值为 {}",
                    low, high
                )
            }
            Self::InvalidHysteresis { margin, low, high } => {
                write!(
                    f,
                    "踏板滞回区间无效：容差为 {}，半踏下阈值为 {}，延音触发阈值为 {}",
                    margin, low, high
                )
            }
            Self::InvalidChannel(channel) => {
                write!(f, "MIDI 通道编号无效：{}，有效范围为 0 至 15", channel)
            }
            Self::InvalidPitch(pitch) => {
                write!(f, "MIDI 音高无效：{}，有效范围为 0 至 127", pitch)
            }
            Self::InvalidVelocity(velocity) => {
                write!(f, "MIDI 力度无效：{}，有效范围为 0 至 127", velocity)
            }
            Self::InvalidCcValue(cc_value) => {
                write!(f, "CC64 控制值无效：{}，有效范围为 0 至 127", cc_value)
            }
            Self::InvalidTickOrder { current, incoming } => {
                write!(
                    f,
                    "时间戳回退无效：当前 tick 为 {}，收到 tick 为 {}",
                    current, incoming
                )
            }
            Self::InvalidWindowConfig { detail } => {
                write!(f, "时间窗口配置无效：{}", detail)
            }
            Self::InvalidVoiceLimit { field, value } => {
                write!(f, "声部数量配置无效：{} = {}", field, value)
            }
        }
    }
}

impl Error for SustainSpecError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct VoiceEntry {
    pub voice_id: u64,
    pub key: NoteKey,
    pub velocity: u8,
    pub state: VoiceState,
    pub note_on_tick: u64,
    pub key_off_tick: Option<u64>,
    pub release_start_tick: Option<u64>,
    pub pedal_hold_start_tick: Option<u64>,
    pub half_pedal_start_tick: Option<u64>,
    pub steal_fade_start_tick: Option<u64>,
    pub catch_count: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelPedalState {
    pub zone: PedalZone,
    pub last_cc_value: u8,
    pub last_change_tick: u64,
    pub retrigger_events: u64,
    pub half_pedal_entries: u64,
}

impl Default for ChannelPedalState {
    fn default() -> Self {
        Self {
            zone: PedalZone::Up,
            last_cc_value: 0,
            last_change_tick: 0,
            retrigger_events: 0,
            half_pedal_entries: 0,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PedalAction {
    NoteStarted {
        voice_id: u64,
        key: NoteKey,
        velocity: u8,
        tick: u64,
    },
    NoteHeldByPedal {
        voice_id: u64,
        key: NoteKey,
        tick: u64,
    },
    NoteEnteredHalfPedal {
        voice_id: u64,
        key: NoteKey,
        cc_value: u8,
        tick: u64,
    },
    NoteReleased {
        voice_id: u64,
        key: NoteKey,
        reason: ReleaseReason,
        tick: u64,
    },
    NoteStolenByRetrigger {
        old_voice_id: u64,
        new_voice_id: u64,
        key: NoteKey,
        policy: SamePitchStealPolicy,
        tick: u64,
    },
    NoteCaughtByPedal {
        voice_id: u64,
        key: NoteKey,
        tick: u64,
    },
    PedalZoneChanged {
        channel: u8,
        from: PedalZone,
        to: PedalZone,
        cc_value: u8,
        tick: u64,
    },
    StuckNoteRecovered {
        voice_id: u64,
        key: NoteKey,
        reason: ReleaseReason,
        tick: u64,
    },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SustainPedalMetrics {
    pub total_note_ons: u64,
    pub total_note_offs: u64,
    pub total_caught_notes: u64,
    pub total_same_pitch_steals: u64,
    pub total_polyphony_steals: u64,
    pub total_half_pedal_releases: u64,
    pub total_stuck_note_recoveries: u64,
    pub total_pedal_transitions: u64,
    pub total_panic_releases: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SustainPedalAuditReport {
    pub active_voice_count: usize,
    pub held_by_pedal_count: usize,
    pub half_pedal_count: usize,
    pub releasing_tail_count: usize,
    pub steal_fading_count: usize,
    pub stuck_risk_voices: BTreeSet<u64>,
    pub channels_down: BTreeSet<u8>,
    pub is_clean_after_release: bool,
}

#[derive(Clone, Debug)]
pub struct SustainPedalRetriggerEngine {
    config: SustainPedalSpecConfig,
    current_tick: u64,
    next_voice_id: u64,
    voices: BTreeMap<u64, VoiceEntry>,
    pitch_index: BTreeMap<NoteKey, BTreeSet<u64>>,
    channels: BTreeMap<u8, ChannelPedalState>,
    metrics: SustainPedalMetrics,
}

impl SustainPedalRetriggerEngine {
    pub fn new(config: SustainPedalSpecConfig) -> Result<Self, SustainSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            current_tick: 0,
            next_voice_id: 1,
            voices: BTreeMap::new(),
            pitch_index: BTreeMap::new(),
            channels: BTreeMap::new(),
            metrics: SustainPedalMetrics::default(),
        })
    }

    pub fn config(&self) -> &SustainPedalSpecConfig {
        &self.config
    }

    pub fn metrics(&self) -> &SustainPedalMetrics {
        &self.metrics
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn channel_zone(&self, channel: u8) -> Result<PedalZone, SustainSpecError> {
        validate_channel(channel)?;
        Ok(self
            .channels
            .get(&channel)
            .map(|state| state.zone)
            .unwrap_or(PedalZone::Up))
    }

    pub fn active_voices(&self) -> &BTreeMap<u64, VoiceEntry> {
        &self.voices
    }

    pub fn voices_for_key(&self, channel: u8, pitch: u8) -> Result<Vec<u64>, SustainSpecError> {
        let key = NoteKey::new(channel, pitch)?;
        Ok(self
            .pitch_index
            .get(&key)
            .map(|ids| ids.iter().copied().collect())
            .unwrap_or_default())
    }

    pub fn advance_to(&mut self, tick: u64) -> Result<Vec<PedalAction>, SustainSpecError> {
        self.ensure_monotonic_tick(tick)?;
        self.current_tick = tick;
        let mut actions = Vec::new();
        self.collect_expired_voices(tick, &mut actions);
        Ok(actions)
    }

    pub fn handle_note_on(
        &mut self,
        channel: u8,
        pitch: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<Vec<PedalAction>, SustainSpecError> {
        let key = NoteKey::new(channel, pitch)?;
        validate_velocity(velocity)?;
        self.ensure_monotonic_tick(tick)?;
        if velocity == 0 {
            return self.handle_note_off(channel, pitch, tick);
        }

        self.current_tick = tick;
        let mut actions = Vec::new();
        self.collect_expired_voices(tick, &mut actions);

        let new_voice_id = self.allocate_voice_id();
        self.apply_same_pitch_steal(key, new_voice_id, tick, &mut actions);
        self.enforce_polyphony_limit(tick, &mut actions);

        let entry = VoiceEntry {
            voice_id: new_voice_id,
            key,
            velocity,
            state: VoiceState::KeyHeld,
            note_on_tick: tick,
            key_off_tick: None,
            release_start_tick: None,
            pedal_hold_start_tick: None,
            half_pedal_start_tick: None,
            steal_fade_start_tick: None,
            catch_count: 0,
        };
        self.voices.insert(new_voice_id, entry);
        self.pitch_index
            .entry(key)
            .or_default()
            .insert(new_voice_id);
        self.metrics.total_note_ons = self.metrics.total_note_ons.saturating_add(1);
        actions.push(PedalAction::NoteStarted {
            voice_id: new_voice_id,
            key,
            velocity,
            tick,
        });
        Ok(actions)
    }

    pub fn handle_note_off(
        &mut self,
        channel: u8,
        pitch: u8,
        tick: u64,
    ) -> Result<Vec<PedalAction>, SustainSpecError> {
        let key = NoteKey::new(channel, pitch)?;
        self.ensure_monotonic_tick(tick)?;
        self.current_tick = tick;

        let mut actions = Vec::new();
        self.collect_expired_voices(tick, &mut actions);
        self.metrics.total_note_offs = self.metrics.total_note_offs.saturating_add(1);

        let zone = self
            .channels
            .get(&channel)
            .map(|state| state.zone)
            .unwrap_or(PedalZone::Up);
        let cc_value = self
            .channels
            .get(&channel)
            .map(|state| state.last_cc_value)
            .unwrap_or(0);

        let matching_ids: Vec<u64> = self
            .pitch_index
            .get(&key)
            .map(|ids| ids.iter().copied().collect())
            .unwrap_or_default();

        for voice_id in matching_ids {
            let should_transition = self
                .voices
                .get(&voice_id)
                .map(|entry| entry.state == VoiceState::KeyHeld)
                .unwrap_or(false);
            if !should_transition {
                continue;
            }
            if let Some(entry) = self.voices.get_mut(&voice_id) {
                entry.key_off_tick = Some(tick);
                match zone {
                    PedalZone::Down => {
                        entry.state = VoiceState::SustainedByPedal;
                        entry.pedal_hold_start_tick = Some(tick);
                        entry.half_pedal_start_tick = None;
                        actions.push(PedalAction::NoteHeldByPedal {
                            voice_id,
                            key,
                            tick,
                        });
                    }
                    PedalZone::HalfPedal => {
                        entry.state = VoiceState::HalfPedalDamping;
                        entry.half_pedal_start_tick = Some(tick);
                        entry.pedal_hold_start_tick = None;
                        actions.push(PedalAction::NoteEnteredHalfPedal {
                            voice_id,
                            key,
                            cc_value,
                            tick,
                        });
                    }
                    PedalZone::Up => {
                        entry.state = VoiceState::ReleasingTail;
                        entry.release_start_tick = Some(tick);
                        entry.pedal_hold_start_tick = None;
                        entry.half_pedal_start_tick = None;
                        actions.push(PedalAction::NoteReleased {
                            voice_id,
                            key,
                            reason: ReleaseReason::KeyOffPedalUp,
                            tick,
                        });
                    }
                }
            }
        }
        Ok(actions)
    }

    pub fn handle_cc64(
        &mut self,
        channel: u8,
        cc_value: u8,
        tick: u64,
    ) -> Result<Vec<PedalAction>, SustainSpecError> {
        validate_channel(channel)?;
        validate_cc_value(cc_value)?;
        self.ensure_monotonic_tick(tick)?;
        self.current_tick = tick;

        let mut actions = Vec::new();
        self.collect_expired_voices(tick, &mut actions);

        let previous_zone = self
            .channels
            .get(&channel)
            .map(|state| state.zone)
            .unwrap_or(PedalZone::Up);
        let next_zone = self.config.classify_cc64(cc_value, previous_zone);

        let state = self.channels.entry(channel).or_default();
        state.last_cc_value = cc_value;
        if next_zone != previous_zone {
            state.zone = next_zone;
            state.last_change_tick = tick;
            if next_zone == PedalZone::Down {
                state.retrigger_events = state.retrigger_events.saturating_add(1);
            }
            if next_zone == PedalZone::HalfPedal {
                state.half_pedal_entries = state.half_pedal_entries.saturating_add(1);
            }
            self.metrics.total_pedal_transitions =
                self.metrics.total_pedal_transitions.saturating_add(1);
            actions.push(PedalAction::PedalZoneChanged {
                channel,
                from: previous_zone,
                to: next_zone,
                cc_value,
                tick,
            });
        }

        match (previous_zone, next_zone) {
            (PedalZone::Up, PedalZone::Down) | (PedalZone::HalfPedal, PedalZone::Down) => {
                self.handle_retrigger_catch(channel, tick, &mut actions);
            }
            (PedalZone::Down, PedalZone::HalfPedal) | (PedalZone::Up, PedalZone::HalfPedal) => {
                self.enter_half_pedal_damping(channel, cc_value, tick, &mut actions);
            }
            (PedalZone::Down, PedalZone::Up) | (PedalZone::HalfPedal, PedalZone::Up) => {
                let reason = if previous_zone == PedalZone::HalfPedal {
                    ReleaseReason::HalfPedalDamped
                } else {
                    ReleaseReason::PedalReleased
                };
                self.release_pedal_held_voices(channel, reason, tick, &mut actions);
            }
            _ => {}
        }

        Ok(actions)
    }

    pub fn all_notes_off(
        &mut self,
        channel: Option<u8>,
        tick: u64,
    ) -> Result<Vec<PedalAction>, SustainSpecError> {
        if let Some(ch) = channel {
            validate_channel(ch)?;
        }
        self.ensure_monotonic_tick(tick)?;
        self.current_tick = tick;

        let mut actions = Vec::new();
        let to_remove: Vec<(u64, NoteKey)> = self
            .voices
            .values()
            .filter(|entry| channel.map(|ch| entry.key.channel == ch).unwrap_or(true))
            .map(|entry| (entry.voice_id, entry.key))
            .collect();

        for (voice_id, key) in to_remove {
            self.remove_voice_record(voice_id, key);
            self.metrics.total_panic_releases = self.metrics.total_panic_releases.saturating_add(1);
            actions.push(PedalAction::NoteReleased {
                voice_id,
                key,
                reason: ReleaseReason::AllNotesOffPanic,
                tick,
            });
        }

        match channel {
            Some(ch) => {
                if let Some(state) = self.channels.get_mut(&ch) {
                    let prev = state.zone;
                    state.zone = PedalZone::Up;
                    state.last_cc_value = 0;
                    state.last_change_tick = tick;
                    if prev != PedalZone::Up {
                        actions.push(PedalAction::PedalZoneChanged {
                            channel: ch,
                            from: prev,
                            to: PedalZone::Up,
                            cc_value: 0,
                            tick,
                        });
                    }
                }
            }
            None => {
                let active_channels: Vec<u8> = self.channels.keys().copied().collect();
                for ch in active_channels {
                    if let Some(state) = self.channels.get_mut(&ch) {
                        let prev = state.zone;
                        state.zone = PedalZone::Up;
                        state.last_cc_value = 0;
                        state.last_change_tick = tick;
                        if prev != PedalZone::Up {
                            actions.push(PedalAction::PedalZoneChanged {
                                channel: ch,
                                from: prev,
                                to: PedalZone::Up,
                                cc_value: 0,
                                tick,
                            });
                        }
                    }
                }
            }
        }
        Ok(actions)
    }

    pub fn audit(&self) -> SustainPedalAuditReport {
        let mut held_by_pedal_count = 0usize;
        let mut half_pedal_count = 0usize;
        let mut releasing_tail_count = 0usize;
        let mut steal_fading_count = 0usize;
        let mut stuck_risk_voices = BTreeSet::new();

        for entry in self.voices.values() {
            match entry.state {
                VoiceState::SustainedByPedal => {
                    held_by_pedal_count += 1;
                    if let Some(start) = entry.pedal_hold_start_tick
                        && self.current_tick.saturating_sub(start)
                            >= self.config.max_sustain_hold_ticks
                    {
                        stuck_risk_voices.insert(entry.voice_id);
                    }
                }
                VoiceState::HalfPedalDamping => {
                    half_pedal_count += 1;
                    if let Some(start) = entry.half_pedal_start_tick
                        && self.current_tick.saturating_sub(start)
                            >= self.config.max_half_pedal_ticks
                    {
                        stuck_risk_voices.insert(entry.voice_id);
                    }
                }
                VoiceState::ReleasingTail => {
                    releasing_tail_count += 1;
                }
                VoiceState::StealFading => {
                    steal_fading_count += 1;
                }
                VoiceState::KeyHeld => {}
            }
        }

        let channels_down: BTreeSet<u8> = self
            .channels
            .iter()
            .filter(|(_, state)| state.zone == PedalZone::Down)
            .map(|(ch, _)| *ch)
            .collect();

        let is_clean_after_release = channels_down.is_empty()
            && held_by_pedal_count == 0
            && half_pedal_count == 0
            && stuck_risk_voices.is_empty();

        SustainPedalAuditReport {
            active_voice_count: self.voices.len(),
            held_by_pedal_count,
            half_pedal_count,
            releasing_tail_count,
            steal_fading_count,
            stuck_risk_voices,
            channels_down,
            is_clean_after_release,
        }
    }

    pub fn render_summary_zh(&self) -> String {
        let report = self.audit();
        format!(
            "延音踏板状态：活跃声部 {}，踏板保持 {}，半踏阻尼 {}，释音尾音 {}，窃取淡出 {}，重触发捕获 {}，同音高窃取 {}，粘音恢复 {}",
            report.active_voice_count,
            report.held_by_pedal_count,
            report.half_pedal_count,
            report.releasing_tail_count,
            report.steal_fading_count,
            self.metrics.total_caught_notes,
            self.metrics.total_same_pitch_steals,
            self.metrics.total_stuck_note_recoveries
        )
    }

    fn ensure_monotonic_tick(&self, incoming: u64) -> Result<(), SustainSpecError> {
        if incoming < self.current_tick {
            return Err(SustainSpecError::InvalidTickOrder {
                current: self.current_tick,
                incoming,
            });
        }
        Ok(())
    }

    fn allocate_voice_id(&mut self) -> u64 {
        let id = self.next_voice_id;
        self.next_voice_id = self.next_voice_id.saturating_add(1);
        id
    }

    fn apply_same_pitch_steal(
        &mut self,
        key: NoteKey,
        new_voice_id: u64,
        tick: u64,
        actions: &mut Vec<PedalAction>,
    ) {
        let existing_ids: Vec<u64> = self
            .pitch_index
            .get(&key)
            .map(|ids| ids.iter().copied().collect())
            .unwrap_or_default();
        if existing_ids.is_empty() {
            return;
        }

        let live_ids: Vec<u64> = existing_ids
            .into_iter()
            .filter(|id| {
                self.voices
                    .get(id)
                    .map(|entry| entry.state != VoiceState::StealFading)
                    .unwrap_or(false)
            })
            .collect();

        if live_ids.is_empty() {
            return;
        }

        let steal_targets: Vec<u64> = match self.config.same_pitch_policy {
            SamePitchStealPolicy::CrossfadeSteal | SamePitchStealPolicy::FastReleaseSteal => {
                live_ids
            }
            SamePitchStealPolicy::AllowOverlap => {
                if live_ids.len() >= self.config.max_same_pitch_voices {
                    let count_to_steal = live_ids
                        .len()
                        .saturating_add(1)
                        .saturating_sub(self.config.max_same_pitch_voices);
                    live_ids.into_iter().take(count_to_steal).collect()
                } else {
                    Vec::new()
                }
            }
        };

        for old_id in steal_targets {
            match self.config.same_pitch_policy {
                SamePitchStealPolicy::FastReleaseSteal => {
                    self.remove_voice_record(old_id, key);
                }
                SamePitchStealPolicy::CrossfadeSteal | SamePitchStealPolicy::AllowOverlap => {
                    if let Some(entry) = self.voices.get_mut(&old_id) {
                        entry.state = VoiceState::StealFading;
                        entry.steal_fade_start_tick = Some(tick);
                        entry.release_start_tick = Some(tick);
                    }
                }
            }
            self.metrics.total_same_pitch_steals =
                self.metrics.total_same_pitch_steals.saturating_add(1);
            actions.push(PedalAction::NoteStolenByRetrigger {
                old_voice_id: old_id,
                new_voice_id,
                key,
                policy: self.config.same_pitch_policy,
                tick,
            });
        }
    }

    fn enforce_polyphony_limit(&mut self, tick: u64, actions: &mut Vec<PedalAction>) {
        while self.voices.len() >= self.config.max_active_voices {
            let victim = self.pick_polyphony_victim();
            match victim {
                Some((voice_id, key)) => {
                    self.remove_voice_record(voice_id, key);
                    self.metrics.total_polyphony_steals =
                        self.metrics.total_polyphony_steals.saturating_add(1);
                    actions.push(PedalAction::NoteReleased {
                        voice_id,
                        key,
                        reason: ReleaseReason::PolyphonyLimitSteal,
                        tick,
                    });
                }
                None => break,
            }
        }
    }

    fn pick_polyphony_victim(&self) -> Option<(u64, NoteKey)> {
        let mut best: Option<(u8, u64, NoteKey)> = None;
        for entry in self.voices.values() {
            let priority = match entry.state {
                VoiceState::StealFading => 0,
                VoiceState::ReleasingTail => 1,
                VoiceState::HalfPedalDamping => 2,
                VoiceState::SustainedByPedal => 3,
                VoiceState::KeyHeld => 4,
            };
            let candidate = (priority, entry.voice_id, entry.key);
            if best.map(|current| candidate < current).unwrap_or(true) {
                best = Some(candidate);
            }
        }
        best.map(|(_, id, key)| (id, key))
    }

    fn handle_retrigger_catch(&mut self, channel: u8, tick: u64, actions: &mut Vec<PedalAction>) {
        if self.config.retrigger_mode == RetriggerMode::Ignore {
            return;
        }
        let window = self.config.retrigger_catch_window_ticks;
        let ids: Vec<u64> = self
            .voices
            .values()
            .filter(|entry| entry.key.channel == channel)
            .map(|entry| entry.voice_id)
            .collect();

        for voice_id in ids {
            if let Some(entry) = self.voices.get_mut(&voice_id) {
                let can_catch = match (self.config.retrigger_mode, entry.state) {
                    (RetriggerMode::CatchRecentlyReleased, VoiceState::ReleasingTail) => entry
                        .release_start_tick
                        .map(|start| tick.saturating_sub(start) <= window)
                        .unwrap_or(false),
                    (RetriggerMode::CatchRecentlyReleased, VoiceState::HalfPedalDamping) => true,
                    (RetriggerMode::FullResustain, VoiceState::ReleasingTail) => true,
                    (RetriggerMode::FullResustain, VoiceState::HalfPedalDamping) => true,
                    _ => false,
                };
                if can_catch {
                    entry.state = VoiceState::SustainedByPedal;
                    entry.pedal_hold_start_tick = Some(tick);
                    entry.half_pedal_start_tick = None;
                    entry.release_start_tick = None;
                    entry.catch_count = entry.catch_count.saturating_add(1);
                    let key = entry.key;
                    self.metrics.total_caught_notes =
                        self.metrics.total_caught_notes.saturating_add(1);
                    actions.push(PedalAction::NoteCaughtByPedal {
                        voice_id,
                        key,
                        tick,
                    });
                }
            }
        }
    }

    fn enter_half_pedal_damping(
        &mut self,
        channel: u8,
        cc_value: u8,
        tick: u64,
        actions: &mut Vec<PedalAction>,
    ) {
        let ids: Vec<u64> = self
            .voices
            .values()
            .filter(|entry| {
                entry.key.channel == channel && entry.state == VoiceState::SustainedByPedal
            })
            .map(|entry| entry.voice_id)
            .collect();

        for voice_id in ids {
            if let Some(entry) = self.voices.get_mut(&voice_id) {
                entry.state = VoiceState::HalfPedalDamping;
                entry.half_pedal_start_tick = Some(tick);
                entry.pedal_hold_start_tick = None;
                let key = entry.key;
                actions.push(PedalAction::NoteEnteredHalfPedal {
                    voice_id,
                    key,
                    cc_value,
                    tick,
                });
            }
        }
    }

    fn release_pedal_held_voices(
        &mut self,
        channel: u8,
        reason: ReleaseReason,
        tick: u64,
        actions: &mut Vec<PedalAction>,
    ) {
        let release_immediately = matches!(
            self.config.stuck_note_policy,
            StuckNoteGuardPolicy::ReleaseOnThresholdDrop | StuckNoteGuardPolicy::StrictBoth
        );
        let ids: Vec<(u64, NoteKey, VoiceState)> = self
            .voices
            .values()
            .filter(|entry| {
                entry.key.channel == channel
                    && matches!(
                        entry.state,
                        VoiceState::SustainedByPedal | VoiceState::HalfPedalDamping
                    )
            })
            .map(|entry| (entry.voice_id, entry.key, entry.state))
            .collect();

        for (voice_id, key, prev_state) in ids {
            if prev_state == VoiceState::HalfPedalDamping {
                self.metrics.total_half_pedal_releases =
                    self.metrics.total_half_pedal_releases.saturating_add(1);
            }
            if release_immediately {
                self.remove_voice_record(voice_id, key);
            } else if let Some(entry) = self.voices.get_mut(&voice_id) {
                entry.state = VoiceState::ReleasingTail;
                entry.release_start_tick = Some(tick);
                entry.pedal_hold_start_tick = None;
                entry.half_pedal_start_tick = None;
            }
            actions.push(PedalAction::NoteReleased {
                voice_id,
                key,
                reason,
                tick,
            });
        }
    }

    fn collect_expired_voices(&mut self, tick: u64, actions: &mut Vec<PedalAction>) {
        let enforce_max_hold = matches!(
            self.config.stuck_note_policy,
            StuckNoteGuardPolicy::ReleaseAfterMaxHold | StuckNoteGuardPolicy::StrictBoth
        );
        let mut removals: Vec<(u64, NoteKey, Option<ReleaseReason>, bool)> = Vec::new();

        for entry in self.voices.values() {
            match entry.state {
                VoiceState::StealFading => {
                    if let Some(start) = entry.steal_fade_start_tick
                        && tick.saturating_sub(start) >= self.config.steal_fade_ticks
                    {
                        removals.push((entry.voice_id, entry.key, None, false));
                    }
                }
                VoiceState::ReleasingTail => {
                    if let Some(start) = entry.release_start_tick
                        && tick.saturating_sub(start) > self.config.retrigger_catch_window_ticks
                    {
                        removals.push((entry.voice_id, entry.key, None, false));
                    }
                }
                VoiceState::HalfPedalDamping => {
                    if let Some(start) = entry.half_pedal_start_tick
                        && tick.saturating_sub(start) >= self.config.max_half_pedal_ticks
                    {
                        removals.push((
                            entry.voice_id,
                            entry.key,
                            Some(ReleaseReason::HalfPedalTimeout),
                            true,
                        ));
                    }
                }
                VoiceState::SustainedByPedal => {
                    if enforce_max_hold
                        && let Some(start) = entry.pedal_hold_start_tick
                        && tick.saturating_sub(start) >= self.config.max_sustain_hold_ticks
                    {
                        removals.push((
                            entry.voice_id,
                            entry.key,
                            Some(ReleaseReason::MaxSustainHoldTimeout),
                            true,
                        ));
                    }
                }
                VoiceState::KeyHeld => {}
            }
        }

        for (voice_id, key, maybe_reason, is_stuck_recovery) in removals {
            self.remove_voice_record(voice_id, key);
            if let Some(reason) = maybe_reason {
                if reason == ReleaseReason::HalfPedalTimeout {
                    self.metrics.total_half_pedal_releases =
                        self.metrics.total_half_pedal_releases.saturating_add(1);
                }
                if is_stuck_recovery {
                    self.metrics.total_stuck_note_recoveries =
                        self.metrics.total_stuck_note_recoveries.saturating_add(1);
                    actions.push(PedalAction::StuckNoteRecovered {
                        voice_id,
                        key,
                        reason,
                        tick,
                    });
                }
            }
        }
    }

    fn remove_voice_record(&mut self, voice_id: u64, key: NoteKey) {
        self.voices.remove(&voice_id);
        let remove_key = if let Some(ids) = self.pitch_index.get_mut(&key) {
            ids.remove(&voice_id);
            ids.is_empty()
        } else {
            false
        };
        if remove_key {
            self.pitch_index.remove(&key);
        }
    }
}

fn validate_channel(channel: u8) -> Result<(), SustainSpecError> {
    if channel > 15 {
        return Err(SustainSpecError::InvalidChannel(channel));
    }
    Ok(())
}

fn validate_pitch(pitch: u8) -> Result<(), SustainSpecError> {
    if pitch > 127 {
        return Err(SustainSpecError::InvalidPitch(pitch));
    }
    Ok(())
}

fn validate_velocity(velocity: u8) -> Result<(), SustainSpecError> {
    if velocity > 127 {
        return Err(SustainSpecError::InvalidVelocity(velocity));
    }
    Ok(())
}

fn validate_cc_value(cc_value: u8) -> Result<(), SustainSpecError> {
    if cc_value > 127 {
        return Err(SustainSpecError::InvalidCcValue(cc_value));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
