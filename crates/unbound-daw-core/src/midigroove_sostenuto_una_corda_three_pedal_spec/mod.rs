use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_THRESHOLD: u8 = 64;
const DEFAULT_UNA_CORDA_SCALE_BPS: u16 = 7200;
const DEFAULT_UNA_CORDA_TIMBRE_SHIFT: i8 = -1;
const DEFAULT_MAX_POLYPHONY: usize = 128;
const MAX_ALLOWED_POLYPHONY: usize = 1024;
const FULL_SCALE_BPS: u16 = 10000;
const MAX_CHANNEL: u8 = 15;
const MAX_MIDI_DATA: u8 = 127;
const MIN_TIMBRE_SHIFT: i8 = -4;
const MAX_TIMBRE_SHIFT: i8 = 4;
const CC_SUSTAIN: u8 = 64;
const CC_SOSTENUTO: u8 = 66;
const CC_UNA_CORDA: u8 = 67;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum PedalId {
    Sustain,
    Sostenuto,
    UnaCorda,
}

impl PedalId {
    pub fn from_cc(cc: u8) -> Result<Self, ThreePedalError> {
        match cc {
            CC_SUSTAIN => Ok(Self::Sustain),
            CC_SOSTENUTO => Ok(Self::Sostenuto),
            CC_UNA_CORDA => Ok(Self::UnaCorda),
            _ => Err(ThreePedalError::InvalidController { cc }),
        }
    }

    pub fn as_cc(self) -> u8 {
        match self {
            Self::Sustain => CC_SUSTAIN,
            Self::Sostenuto => CC_SOSTENUTO,
            Self::UnaCorda => CC_UNA_CORDA,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sustain => "延音踏板(CC64)",
            Self::Sostenuto => "中踏板锁音(CC66)",
            Self::UnaCorda => "柔音踏板(CC67)",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct VoiceKey {
    pub channel: u8,
    pub note: u8,
}

impl VoiceKey {
    pub fn new(channel: u8, note: u8) -> Result<Self, ThreePedalError> {
        if channel > MAX_CHANNEL {
            return Err(ThreePedalError::InvalidChannel { channel });
        }
        if note > MAX_MIDI_DATA {
            return Err(ThreePedalError::InvalidNote { note });
        }
        Ok(Self { channel, note })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ThreePedalConfig {
    pub sustain_threshold: u8,
    pub sostenuto_threshold: u8,
    pub una_corda_threshold: u8,
    pub una_corda_velocity_scale_bps: u16,
    pub una_corda_timbre_shift: i8,
    pub allow_sostenuto_capture_pedal_only: bool,
    pub max_polyphony: usize,
}

impl ThreePedalConfig {
    pub fn default_grand_piano() -> Self {
        Self {
            sustain_threshold: DEFAULT_THRESHOLD,
            sostenuto_threshold: DEFAULT_THRESHOLD,
            una_corda_threshold: DEFAULT_THRESHOLD,
            una_corda_velocity_scale_bps: DEFAULT_UNA_CORDA_SCALE_BPS,
            una_corda_timbre_shift: DEFAULT_UNA_CORDA_TIMBRE_SHIFT,
            allow_sostenuto_capture_pedal_only: false,
            max_polyphony: DEFAULT_MAX_POLYPHONY,
        }
    }

    pub fn validate(&self) -> Result<(), ThreePedalError> {
        validate_threshold(PedalId::Sustain, self.sustain_threshold)?;
        validate_threshold(PedalId::Sostenuto, self.sostenuto_threshold)?;
        validate_threshold(PedalId::UnaCorda, self.una_corda_threshold)?;
        if self.una_corda_velocity_scale_bps == 0
            || self.una_corda_velocity_scale_bps > FULL_SCALE_BPS
        {
            return Err(ThreePedalError::InvalidVelocityScale {
                bps: self.una_corda_velocity_scale_bps,
            });
        }
        if self.una_corda_timbre_shift < MIN_TIMBRE_SHIFT
            || self.una_corda_timbre_shift > MAX_TIMBRE_SHIFT
        {
            return Err(ThreePedalError::InvalidTimbreShift {
                shift: self.una_corda_timbre_shift,
            });
        }
        if self.max_polyphony == 0 || self.max_polyphony > MAX_ALLOWED_POLYPHONY {
            return Err(ThreePedalError::InvalidPolyphony {
                max_polyphony: self.max_polyphony,
            });
        }
        Ok(())
    }
}

impl Default for ThreePedalConfig {
    fn default() -> Self {
        Self::default_grand_piano()
    }
}

fn validate_threshold(pedal: PedalId, threshold: u8) -> Result<(), ThreePedalError> {
    if threshold == 0 || threshold > MAX_MIDI_DATA {
        return Err(ThreePedalError::InvalidThreshold { pedal, threshold });
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReleaseReason {
    KeyUp,
    SustainReleased,
    SostenutoReleased,
    AllNotesOff,
    VoiceLimitEvicted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VoiceHoldState {
    pub key_down: bool,
    pub sustain_held: bool,
    pub sostenuto_locked: bool,
    pub attack_velocity: u8,
    pub effective_velocity: u8,
    pub timbre_layer_offset: i8,
    pub attack_una_corda: bool,
    pub attack_tick: u64,
    pub last_update_tick: u64,
}

impl VoiceHoldState {
    pub fn is_sounding(&self) -> bool {
        self.key_down || self.sustain_held || self.sostenuto_locked
    }

    pub fn is_sustain_only(&self) -> bool {
        self.sustain_held && !self.key_down && !self.sostenuto_locked
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PedalAction {
    NoteSounded {
        key: VoiceKey,
        raw_velocity: u8,
        effective_velocity: u8,
        timbre_layer_offset: i8,
        una_corda_active: bool,
        tick: u64,
    },
    NoteRetriggered {
        key: VoiceKey,
        raw_velocity: u8,
        effective_velocity: u8,
        timbre_layer_offset: i8,
        una_corda_active: bool,
        tick: u64,
    },
    NoteReleased {
        key: VoiceKey,
        reason: ReleaseReason,
        tick: u64,
    },
    SostenutoCaptured {
        captured_notes: BTreeSet<VoiceKey>,
        ignored_sustain_only: BTreeSet<VoiceKey>,
        tick: u64,
    },
    SostenutoReleasedAll {
        released_notes: BTreeSet<VoiceKey>,
        tick: u64,
    },
    SustainChanged {
        active: bool,
        value: u8,
        released_notes: BTreeSet<VoiceKey>,
        tick: u64,
    },
    UnaCordaChanged {
        active: bool,
        value: u8,
        velocity_scale_bps: u16,
        timbre_layer_offset: i8,
        tick: u64,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThreePedalSnapshot {
    pub sustain_value: u8,
    pub sostenuto_value: u8,
    pub una_corda_value: u8,
    pub sustain_active: bool,
    pub sostenuto_active: bool,
    pub una_corda_active: bool,
    pub active_velocity_scale_bps: u16,
    pub active_timbre_shift: i8,
    pub pressed_keys: BTreeSet<VoiceKey>,
    pub sostenuto_snapshot: BTreeSet<VoiceKey>,
    pub sustain_only_keys: BTreeSet<VoiceKey>,
    pub active_voices: BTreeMap<VoiceKey, VoiceHoldState>,
    pub last_tick: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThreePedalError {
    InvalidChannel { channel: u8 },
    InvalidNote { note: u8 },
    InvalidVelocity { velocity: u8 },
    InvalidController { cc: u8 },
    InvalidControllerValue { value: u8 },
    InvalidThreshold { pedal: PedalId, threshold: u8 },
    InvalidVelocityScale { bps: u16 },
    InvalidTimbreShift { shift: i8 },
    InvalidPolyphony { max_polyphony: usize },
    NonMonotonicTick { previous: u64, current: u64 },
}

impl fmt::Display for ThreePedalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道超出范围：{}（允许 0..=15）", channel)
            }
            Self::InvalidNote { note } => {
                write!(f, "MIDI 音符编号超出范围：{}（允许 0..=127）", note)
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "MIDI 力度值超出范围：{}（允许 0..=127）", velocity)
            }
            Self::InvalidController { cc } => {
                write!(
                    f,
                    "不支持的踏板控制器编号：CC{}（仅支持 CC64/CC66/CC67）",
                    cc
                )
            }
            Self::InvalidControllerValue { value } => {
                write!(f, "踏板控制器值超出范围：{}（允许 0..=127）", value)
            }
            Self::InvalidThreshold { pedal, threshold } => {
                write!(
                    f,
                    "{}触发阈值无效：{}（允许 1..=127）",
                    pedal.label_zh(),
                    threshold
                )
            }
            Self::InvalidVelocityScale { bps } => {
                write!(f, "柔音踏板力度缩放万分比无效：{}（允许 1..=10000）", bps)
            }
            Self::InvalidTimbreShift { shift } => {
                write!(f, "柔音踏板音色层偏移无效：{}（允许 -4..=4）", shift)
            }
            Self::InvalidPolyphony { max_polyphony } => {
                write!(
                    f,
                    "最大复音数配置无效：{}（允许 1..={}）",
                    max_polyphony, MAX_ALLOWED_POLYPHONY
                )
            }
            Self::NonMonotonicTick { previous, current } => {
                write!(
                    f,
                    "事件时间戳未单调递增：上一时刻 {}，当前时刻 {}",
                    previous, current
                )
            }
        }
    }
}

impl Error for ThreePedalError {}

#[derive(Clone, Debug)]
pub struct ThreePedalEngine {
    config: ThreePedalConfig,
    sustain_value: u8,
    sostenuto_value: u8,
    una_corda_value: u8,
    sustain_active: bool,
    sostenuto_active: bool,
    una_corda_active: bool,
    pressed_keys: BTreeSet<VoiceKey>,
    sostenuto_snapshot: BTreeSet<VoiceKey>,
    active_voices: BTreeMap<VoiceKey, VoiceHoldState>,
    last_tick: u64,
    has_seen_tick: bool,
}

impl ThreePedalEngine {
    pub fn new(config: ThreePedalConfig) -> Result<Self, ThreePedalError> {
        config.validate()?;
        Ok(Self {
            config,
            sustain_value: 0,
            sostenuto_value: 0,
            una_corda_value: 0,
            sustain_active: false,
            sostenuto_active: false,
            una_corda_active: false,
            pressed_keys: BTreeSet::new(),
            sostenuto_snapshot: BTreeSet::new(),
            active_voices: BTreeMap::new(),
            last_tick: 0,
            has_seen_tick: false,
        })
    }

    pub fn config(&self) -> &ThreePedalConfig {
        &self.config
    }

    pub fn sustain_value(&self) -> u8 {
        self.sustain_value
    }

    pub fn sostenuto_value(&self) -> u8 {
        self.sostenuto_value
    }

    pub fn una_corda_value(&self) -> u8 {
        self.una_corda_value
    }

    pub fn is_sustain_active(&self) -> bool {
        self.sustain_active
    }

    pub fn is_sostenuto_active(&self) -> bool {
        self.sostenuto_active
    }

    pub fn is_una_corda_active(&self) -> bool {
        self.una_corda_active
    }

    pub fn pressed_keys(&self) -> &BTreeSet<VoiceKey> {
        &self.pressed_keys
    }

    pub fn sostenuto_snapshot(&self) -> &BTreeSet<VoiceKey> {
        &self.sostenuto_snapshot
    }

    pub fn active_voices(&self) -> &BTreeMap<VoiceKey, VoiceHoldState> {
        &self.active_voices
    }

    pub fn current_velocity_scale_bps(&self) -> u16 {
        self.velocity_scale_bps_for_depth(self.una_corda_value)
    }

    pub fn current_timbre_shift(&self) -> i8 {
        if self.una_corda_active {
            self.config.una_corda_timbre_shift
        } else {
            0
        }
    }

    pub fn velocity_scale_bps_for_depth(&self, depth: u8) -> u16 {
        let clamped_depth = depth.min(MAX_MIDI_DATA);
        if clamped_depth < self.config.una_corda_threshold {
            return FULL_SCALE_BPS;
        }
        if clamped_depth == MAX_MIDI_DATA {
            return self.config.una_corda_velocity_scale_bps;
        }
        let span = u64::from(MAX_MIDI_DATA - self.config.una_corda_threshold + 1);
        let progress = u64::from(clamped_depth - self.config.una_corda_threshold + 1);
        let reduction = u64::from(FULL_SCALE_BPS - self.config.una_corda_velocity_scale_bps);
        let delta = (reduction * progress + span / 2) / span;
        let scaled = u64::from(FULL_SCALE_BPS).saturating_sub(delta);
        scaled.max(u64::from(self.config.una_corda_velocity_scale_bps)) as u16
    }

    pub fn effective_velocity(&self, raw_velocity: u8) -> Result<u8, ThreePedalError> {
        self.effective_velocity_for_depth(raw_velocity, self.una_corda_value)
    }

    pub fn effective_velocity_for_depth(
        &self,
        raw_velocity: u8,
        depth: u8,
    ) -> Result<u8, ThreePedalError> {
        if raw_velocity > MAX_MIDI_DATA {
            return Err(ThreePedalError::InvalidVelocity {
                velocity: raw_velocity,
            });
        }
        if depth > MAX_MIDI_DATA {
            return Err(ThreePedalError::InvalidControllerValue { value: depth });
        }
        if raw_velocity == 0 {
            return Ok(0);
        }
        let bps = u64::from(self.velocity_scale_bps_for_depth(depth));
        let scaled = (u64::from(raw_velocity) * bps + u64::from(FULL_SCALE_BPS) / 2)
            / u64::from(FULL_SCALE_BPS);
        Ok(scaled.clamp(1, u64::from(MAX_MIDI_DATA)) as u8)
    }

    pub fn note_on(
        &mut self,
        channel: u8,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<Vec<PedalAction>, ThreePedalError> {
        let key = VoiceKey::new(channel, note)?;
        if velocity > MAX_MIDI_DATA {
            return Err(ThreePedalError::InvalidVelocity { velocity });
        }
        if velocity == 0 {
            return self.note_off(channel, note, tick);
        }
        self.advance_tick(tick)?;

        let eff_vel = self.effective_velocity(velocity)?;
        let timbre_shift = self.current_timbre_shift();
        let una_corda = self.una_corda_active;
        let mut actions = Vec::new();

        self.pressed_keys.insert(key);
        let kept_sostenuto = self.sostenuto_active && self.sostenuto_snapshot.contains(&key);

        if let Some(existing) = self.active_voices.get_mut(&key) {
            existing.key_down = true;
            existing.sustain_held = false;
            existing.sostenuto_locked = kept_sostenuto || existing.sostenuto_locked;
            existing.attack_velocity = velocity;
            existing.effective_velocity = eff_vel;
            existing.timbre_layer_offset = timbre_shift;
            existing.attack_una_corda = una_corda;
            existing.attack_tick = tick;
            existing.last_update_tick = tick;
            actions.push(PedalAction::NoteRetriggered {
                key,
                raw_velocity: velocity,
                effective_velocity: eff_vel,
                timbre_layer_offset: timbre_shift,
                una_corda_active: una_corda,
                tick,
            });
            return Ok(actions);
        }

        if self.active_voices.len() >= self.config.max_polyphony
            && let Some(evicted) = self.select_eviction_candidate()
        {
            self.active_voices.remove(&evicted);
            self.sostenuto_snapshot.remove(&evicted);
            self.pressed_keys.remove(&evicted);
            actions.push(PedalAction::NoteReleased {
                key: evicted,
                reason: ReleaseReason::VoiceLimitEvicted,
                tick,
            });
        }

        let state = VoiceHoldState {
            key_down: true,
            sustain_held: false,
            sostenuto_locked: kept_sostenuto,
            attack_velocity: velocity,
            effective_velocity: eff_vel,
            timbre_layer_offset: timbre_shift,
            attack_una_corda: una_corda,
            attack_tick: tick,
            last_update_tick: tick,
        };
        self.active_voices.insert(key, state);
        actions.push(PedalAction::NoteSounded {
            key,
            raw_velocity: velocity,
            effective_velocity: eff_vel,
            timbre_layer_offset: timbre_shift,
            una_corda_active: una_corda,
            tick,
        });
        Ok(actions)
    }

    pub fn note_off(
        &mut self,
        channel: u8,
        note: u8,
        tick: u64,
    ) -> Result<Vec<PedalAction>, ThreePedalError> {
        let key = VoiceKey::new(channel, note)?;
        self.advance_tick(tick)?;
        self.pressed_keys.remove(&key);

        let mut actions = Vec::new();
        let should_remove = if let Some(state) = self.active_voices.get_mut(&key) {
            state.key_down = false;
            state.last_update_tick = tick;
            if self.sustain_active {
                state.sustain_held = true;
            }
            !state.is_sounding()
        } else {
            false
        };

        if should_remove {
            self.active_voices.remove(&key);
            actions.push(PedalAction::NoteReleased {
                key,
                reason: ReleaseReason::KeyUp,
                tick,
            });
        }
        Ok(actions)
    }

    pub fn control_change(
        &mut self,
        cc: u8,
        value: u8,
        tick: u64,
    ) -> Result<Vec<PedalAction>, ThreePedalError> {
        let pedal = PedalId::from_cc(cc)?;
        if value > MAX_MIDI_DATA {
            return Err(ThreePedalError::InvalidControllerValue { value });
        }
        self.advance_tick(tick)?;

        match pedal {
            PedalId::Sustain => Ok(self.apply_sustain(value, tick)),
            PedalId::Sostenuto => Ok(self.apply_sostenuto(value, tick)),
            PedalId::UnaCorda => Ok(self.apply_una_corda(value, tick)),
        }
    }

    pub fn all_notes_off(&mut self, tick: u64) -> Result<Vec<PedalAction>, ThreePedalError> {
        self.advance_tick(tick)?;
        let keys: Vec<VoiceKey> = self.active_voices.keys().copied().collect();
        self.active_voices.clear();
        self.pressed_keys.clear();
        self.sostenuto_snapshot.clear();
        let mut actions = Vec::with_capacity(keys.len());
        for key in keys {
            actions.push(PedalAction::NoteReleased {
                key,
                reason: ReleaseReason::AllNotesOff,
                tick,
            });
        }
        Ok(actions)
    }

    pub fn reset(&mut self) {
        self.sustain_value = 0;
        self.sostenuto_value = 0;
        self.una_corda_value = 0;
        self.sustain_active = false;
        self.sostenuto_active = false;
        self.una_corda_active = false;
        self.pressed_keys.clear();
        self.sostenuto_snapshot.clear();
        self.active_voices.clear();
        self.last_tick = 0;
        self.has_seen_tick = false;
    }

    pub fn snapshot(&self) -> ThreePedalSnapshot {
        let sustain_only_keys = self
            .active_voices
            .iter()
            .filter_map(|(key, state)| {
                if state.is_sustain_only() {
                    Some(*key)
                } else {
                    None
                }
            })
            .collect();
        ThreePedalSnapshot {
            sustain_value: self.sustain_value,
            sostenuto_value: self.sostenuto_value,
            una_corda_value: self.una_corda_value,
            sustain_active: self.sustain_active,
            sostenuto_active: self.sostenuto_active,
            una_corda_active: self.una_corda_active,
            active_velocity_scale_bps: self.current_velocity_scale_bps(),
            active_timbre_shift: self.current_timbre_shift(),
            pressed_keys: self.pressed_keys.clone(),
            sostenuto_snapshot: self.sostenuto_snapshot.clone(),
            sustain_only_keys,
            active_voices: self.active_voices.clone(),
            last_tick: self.last_tick,
        }
    }

    fn advance_tick(&mut self, tick: u64) -> Result<(), ThreePedalError> {
        if self.has_seen_tick && tick < self.last_tick {
            return Err(ThreePedalError::NonMonotonicTick {
                previous: self.last_tick,
                current: tick,
            });
        }
        self.last_tick = tick;
        self.has_seen_tick = true;
        Ok(())
    }

    fn apply_sustain(&mut self, value: u8, tick: u64) -> Vec<PedalAction> {
        let was_active = self.sustain_active;
        let now_active = value >= self.config.sustain_threshold;
        self.sustain_value = value;
        self.sustain_active = now_active;

        let mut actions = Vec::new();
        let mut released_notes = BTreeSet::new();

        if was_active && !now_active {
            for (key, state) in &mut self.active_voices {
                if state.sustain_held {
                    state.sustain_held = false;
                    state.last_update_tick = tick;
                    if !state.is_sounding() {
                        released_notes.insert(*key);
                    }
                }
            }
            for key in &released_notes {
                self.active_voices.remove(key);
                actions.push(PedalAction::NoteReleased {
                    key: *key,
                    reason: ReleaseReason::SustainReleased,
                    tick,
                });
            }
        }

        if was_active != now_active {
            actions.push(PedalAction::SustainChanged {
                active: now_active,
                value,
                released_notes,
                tick,
            });
        }
        actions
    }

    fn apply_sostenuto(&mut self, value: u8, tick: u64) -> Vec<PedalAction> {
        let was_active = self.sostenuto_active;
        let now_active = value >= self.config.sostenuto_threshold;
        self.sostenuto_value = value;
        self.sostenuto_active = now_active;

        let mut actions = Vec::new();

        if !was_active && now_active {
            let mut captured_notes = BTreeSet::new();
            let mut ignored_sustain_only = BTreeSet::new();

            for (key, state) in &mut self.active_voices {
                if state.key_down {
                    state.sostenuto_locked = true;
                    state.last_update_tick = tick;
                    captured_notes.insert(*key);
                } else if state.sustain_held {
                    if self.config.allow_sostenuto_capture_pedal_only {
                        state.sostenuto_locked = true;
                        state.last_update_tick = tick;
                        captured_notes.insert(*key);
                    } else {
                        ignored_sustain_only.insert(*key);
                    }
                }
            }
            self.sostenuto_snapshot = captured_notes.clone();
            actions.push(PedalAction::SostenutoCaptured {
                captured_notes,
                ignored_sustain_only,
                tick,
            });
        } else if was_active && !now_active {
            let mut released_notes = BTreeSet::new();
            let snapshot = core::mem::take(&mut self.sostenuto_snapshot);

            for key in snapshot {
                let should_remove = if let Some(state) = self.active_voices.get_mut(&key) {
                    state.sostenuto_locked = false;
                    state.last_update_tick = tick;
                    !state.is_sounding()
                } else {
                    false
                };
                if should_remove {
                    self.active_voices.remove(&key);
                    released_notes.insert(key);
                }
            }

            for key in &released_notes {
                actions.push(PedalAction::NoteReleased {
                    key: *key,
                    reason: ReleaseReason::SostenutoReleased,
                    tick,
                });
            }
            actions.push(PedalAction::SostenutoReleasedAll {
                released_notes,
                tick,
            });
        }

        actions
    }

    fn apply_una_corda(&mut self, value: u8, tick: u64) -> Vec<PedalAction> {
        let was_active = self.una_corda_active;
        let prev_scale = self.current_velocity_scale_bps();
        let prev_shift = self.current_timbre_shift();
        let now_active = value >= self.config.una_corda_threshold;
        self.una_corda_value = value;
        self.una_corda_active = now_active;
        let new_scale = self.current_velocity_scale_bps();
        let new_shift = self.current_timbre_shift();

        if was_active != now_active || prev_scale != new_scale || prev_shift != new_shift {
            vec![PedalAction::UnaCordaChanged {
                active: now_active,
                value,
                velocity_scale_bps: new_scale,
                timbre_layer_offset: new_shift,
                tick,
            }]
        } else {
            Vec::new()
        }
    }

    fn select_eviction_candidate(&self) -> Option<VoiceKey> {
        let sustain_only = self
            .active_voices
            .iter()
            .filter(|(_, state)| state.is_sustain_only())
            .min_by_key(|(key, state)| (state.attack_tick, **key))
            .map(|(key, _)| *key);
        if sustain_only.is_some() {
            return sustain_only;
        }
        let non_pressed = self
            .active_voices
            .iter()
            .filter(|(_, state)| !state.key_down)
            .min_by_key(|(key, state)| (state.attack_tick, **key))
            .map(|(key, _)| *key);
        if non_pressed.is_some() {
            return non_pressed;
        }
        self.active_voices
            .iter()
            .min_by_key(|(key, state)| (state.attack_tick, **key))
            .map(|(key, _)| *key)
    }
}

#[cfg(test)]
mod tests;
