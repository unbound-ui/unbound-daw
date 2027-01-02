use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VALUE: u8 = 127;
const DEFAULT_HALF_ENTER: u8 = 36;
const DEFAULT_HALF_EXIT: u8 = 28;
const DEFAULT_FULL_ENTER: u8 = 92;
const DEFAULT_FULL_EXIT: u8 = 84;
const DEFAULT_RELEASED_EXIT: u8 = 24;
const DEFAULT_MIN_HOLD_SAMPLES: u64 = 64;
const DEFAULT_MIN_RELEASE_MS: f64 = 18.0;
const DEFAULT_MAX_RELEASE_MS: f64 = 4800.0;
const DEFAULT_PPQ: u32 = 960;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_MAX_POLYPHONY: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum HalfDampError {
    InvalidMidiChannel { channel: u8 },
    InvalidMidiNote { note: u8 },
    InvalidCcValue { value: u8 },
    InvalidVelocity { value: u8 },
    InvalidThresholdOrder { detail: &'static str },
    InvalidCurveParameter { detail: &'static str },
    InvalidDebounceSamples { value: u64 },
    InvalidSampleRate { value: u32 },
    InvalidMaxPolyphony { value: usize },
    InvalidReleaseTimeMs { value: f64 },
    InvalidTimeTick { current: u64, incoming: u64 },
}

impl fmt::Display for HalfDampError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiChannel { channel } => {
                write!(f, "非法的 MIDI 通道号: {channel}，有效范围为 0..=15")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "非法的 MIDI 音符号: {note}，有效范围为 0..=127")
            }
            Self::InvalidCcValue { value } => {
                write!(f, "非法的 CC64 延音踏板数值: {value}，有效范围为 0..=127")
            }
            Self::InvalidVelocity { value } => {
                write!(f, "非法的 MIDI 力度值: {value}，有效范围为 0..=127")
            }
            Self::InvalidThresholdOrder { detail } => {
                write!(f, "延音踏板滞回阈值顺序非法: {detail}")
            }
            Self::InvalidCurveParameter { detail } => {
                write!(f, "半踏阻尼曲线参数非法: {detail}")
            }
            Self::InvalidDebounceSamples { value } => {
                write!(f, "去抖采样数非法: {value}，需小于等于 480000")
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率非法: {value}，必须大于 0")
            }
            Self::InvalidMaxPolyphony { value } => {
                write!(f, "最大复音数非法: {value}，有效范围为 1..=512")
            }
            Self::InvalidReleaseTimeMs { value } => {
                write!(
                    f,
                    "释放时间非法: {value}，必须为有限正数且满足最小值不大于最大值"
                )
            }
            Self::InvalidTimeTick { current, incoming } => {
                write!(f, "事件时间刻度回退: 当前为 {current}，收到 {incoming}")
            }
        }
    }
}

impl std::error::Error for HalfDampError {}

pub fn validate_channel(channel: u8) -> Result<u8, HalfDampError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(HalfDampError::InvalidMidiChannel { channel });
    }
    Ok(channel)
}

pub fn validate_note(note: u8) -> Result<u8, HalfDampError> {
    if note > MAX_MIDI_VALUE {
        return Err(HalfDampError::InvalidMidiNote { note });
    }
    Ok(note)
}

pub fn validate_cc_value(value: u8) -> Result<u8, HalfDampError> {
    if value > MAX_MIDI_VALUE {
        return Err(HalfDampError::InvalidCcValue { value });
    }
    Ok(value)
}

pub fn validate_velocity(value: u8) -> Result<u8, HalfDampError> {
    if value > MAX_MIDI_VALUE {
        return Err(HalfDampError::InvalidVelocity { value });
    }
    Ok(value)
}

pub fn normalized_pedal_depth(cc_value: u8) -> Result<f64, HalfDampError> {
    let validated = validate_cc_value(cc_value)?;
    Ok(f64::from(validated) / f64::from(MAX_MIDI_VALUE))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PedalZone {
    Released,
    HalfPedal,
    FullSustain,
}

impl PedalZone {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Released => "完全抬起",
            Self::HalfPedal => "连续半踏",
            Self::FullSustain => "完全延音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HysteresisThresholds {
    pub released_exit: u8,
    pub half_enter: u8,
    pub half_exit: u8,
    pub full_enter: u8,
    pub full_exit: u8,
    pub min_hold_samples: u64,
}

impl Default for HysteresisThresholds {
    fn default() -> Self {
        Self {
            released_exit: DEFAULT_RELEASED_EXIT,
            half_enter: DEFAULT_HALF_ENTER,
            half_exit: DEFAULT_HALF_EXIT,
            full_enter: DEFAULT_FULL_ENTER,
            full_exit: DEFAULT_FULL_EXIT,
            min_hold_samples: DEFAULT_MIN_HOLD_SAMPLES,
        }
    }
}

impl HysteresisThresholds {
    pub fn new(
        released_exit: u8,
        half_enter: u8,
        half_exit: u8,
        full_enter: u8,
        full_exit: u8,
        min_hold_samples: u64,
    ) -> Result<Self, HalfDampError> {
        let candidate = Self {
            released_exit,
            half_enter,
            half_exit,
            full_enter,
            full_exit,
            min_hold_samples,
        };
        candidate.validate()?;
        Ok(candidate)
    }

    pub fn validate(&self) -> Result<(), HalfDampError> {
        validate_cc_value(self.released_exit)?;
        validate_cc_value(self.half_enter)?;
        validate_cc_value(self.half_exit)?;
        validate_cc_value(self.full_enter)?;
        validate_cc_value(self.full_exit)?;
        if self.min_hold_samples > 480_000 {
            return Err(HalfDampError::InvalidDebounceSamples {
                value: self.min_hold_samples,
            });
        }
        if self.half_enter == 0 || self.half_enter >= self.full_enter {
            return Err(HalfDampError::InvalidThresholdOrder {
                detail: "需满足 0 < half_enter < full_enter",
            });
        }
        if self.half_exit >= self.half_enter {
            return Err(HalfDampError::InvalidThresholdOrder {
                detail: "需满足 half_exit < half_enter 以形成半踏下滞回区",
            });
        }
        if self.full_exit >= self.full_enter {
            return Err(HalfDampError::InvalidThresholdOrder {
                detail: "需满足 full_exit < full_enter 以形成全延音滞回区",
            });
        }
        if self.released_exit > self.half_enter {
            return Err(HalfDampError::InvalidThresholdOrder {
                detail: "需满足 released_exit <= half_enter",
            });
        }
        if self.half_exit >= self.full_exit {
            return Err(HalfDampError::InvalidThresholdOrder {
                detail: "需满足 half_exit < full_exit",
            });
        }
        Ok(())
    }

    pub fn classify_next_zone(
        &self,
        current: PedalZone,
        cc_value: u8,
    ) -> Result<PedalZone, HalfDampError> {
        self.validate()?;
        let val = validate_cc_value(cc_value)?;
        let next = match current {
            PedalZone::Released => {
                if val >= self.full_enter {
                    PedalZone::FullSustain
                } else if val >= self.half_enter {
                    PedalZone::HalfPedal
                } else {
                    PedalZone::Released
                }
            }
            PedalZone::HalfPedal => {
                if val >= self.full_enter {
                    PedalZone::FullSustain
                } else if val <= self.half_exit {
                    PedalZone::Released
                } else {
                    PedalZone::HalfPedal
                }
            }
            PedalZone::FullSustain => {
                if val <= self.half_exit {
                    PedalZone::Released
                } else if val <= self.full_exit {
                    PedalZone::HalfPedal
                } else {
                    PedalZone::FullSustain
                }
            }
        };
        Ok(next)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PedalTransition {
    pub previous_zone: PedalZone,
    pub next_zone: PedalZone,
    pub cc_value: u8,
    pub changed: bool,
    pub debounced: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HysteresisTracker {
    thresholds: HysteresisThresholds,
    current_zone: PedalZone,
    last_transition_sample: u64,
    last_cc_value: u8,
    transition_count: u64,
    debounced_count: u64,
}

impl HysteresisTracker {
    pub fn new(thresholds: HysteresisThresholds) -> Result<Self, HalfDampError> {
        thresholds.validate()?;
        Ok(Self {
            thresholds,
            current_zone: PedalZone::Released,
            last_transition_sample: 0,
            last_cc_value: 0,
            transition_count: 0,
            debounced_count: 0,
        })
    }

    pub fn current_zone(&self) -> PedalZone {
        self.current_zone
    }

    pub fn last_cc_value(&self) -> u8 {
        self.last_cc_value
    }

    pub fn transition_count(&self) -> u64 {
        self.transition_count
    }

    pub fn debounced_count(&self) -> u64 {
        self.debounced_count
    }

    pub fn update(
        &mut self,
        cc_value: u8,
        sample_pos: u64,
    ) -> Result<PedalTransition, HalfDampError> {
        let val = validate_cc_value(cc_value)?;
        let candidate = self.thresholds.classify_next_zone(self.current_zone, val)?;
        self.last_cc_value = val;
        if candidate == self.current_zone {
            return Ok(PedalTransition {
                previous_zone: self.current_zone,
                next_zone: self.current_zone,
                cc_value: val,
                changed: false,
                debounced: false,
            });
        }
        let elapsed = sample_pos.saturating_sub(self.last_transition_sample);
        if self.transition_count > 0 && elapsed < self.thresholds.min_hold_samples {
            self.debounced_count = self.debounced_count.saturating_add(1);
            return Ok(PedalTransition {
                previous_zone: self.current_zone,
                next_zone: self.current_zone,
                cc_value: val,
                changed: false,
                debounced: true,
            });
        }
        let previous = self.current_zone;
        self.current_zone = candidate;
        self.last_transition_sample = sample_pos;
        self.transition_count = self.transition_count.saturating_add(1);
        Ok(PedalTransition {
            previous_zone: previous,
            next_zone: candidate,
            cc_value: val,
            changed: true,
            debounced: false,
        })
    }

    pub fn reset(&mut self, sample_pos: u64) {
        self.current_zone = PedalZone::Released;
        self.last_transition_sample = sample_pos;
        self.last_cc_value = 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DampingCurveKind {
    Linear,
    Quadratic,
    Exponential { steepness: f64 },
    SCurve,
    PiecewiseThreePoint { mid_cc: u8, mid_damping: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DampingCurveSpec {
    pub kind: DampingCurveKind,
    pub min_release_ms: f64,
    pub max_release_ms: f64,
    pub thresholds: HysteresisThresholds,
}

impl Default for DampingCurveSpec {
    fn default() -> Self {
        Self {
            kind: DampingCurveKind::SCurve,
            min_release_ms: DEFAULT_MIN_RELEASE_MS,
            max_release_ms: DEFAULT_MAX_RELEASE_MS,
            thresholds: HysteresisThresholds::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DampingSample {
    pub cc_value: u8,
    pub normalized_depth: f64,
    pub zone: PedalZone,
    pub damping_factor: f64,
    pub release_ms: f64,
    pub decay_rate_per_sec: f64,
}

impl DampingCurveSpec {
    pub fn validate(&self) -> Result<(), HalfDampError> {
        self.thresholds.validate()?;
        if !self.min_release_ms.is_finite()
            || !self.max_release_ms.is_finite()
            || self.min_release_ms <= 0.0
            || self.max_release_ms < self.min_release_ms
        {
            return Err(HalfDampError::InvalidReleaseTimeMs {
                value: self.min_release_ms,
            });
        }
        match self.kind {
            DampingCurveKind::Exponential { steepness } => {
                if !steepness.is_finite() || steepness <= 0.0 || steepness > 12.0 {
                    return Err(HalfDampError::InvalidCurveParameter {
                        detail: "指数曲线陡度必须为 (0.0, 12.0] 范围内的有限数",
                    });
                }
            }
            DampingCurveKind::PiecewiseThreePoint {
                mid_cc,
                mid_damping,
            } => {
                if mid_cc == 0 || mid_cc >= MAX_MIDI_VALUE {
                    return Err(HalfDampError::InvalidCurveParameter {
                        detail: "三点分段曲线中点 CC 值必须位于 1..=126",
                    });
                }
                if !mid_damping.is_finite() || !(0.0..=1.0).contains(&mid_damping) {
                    return Err(HalfDampError::InvalidCurveParameter {
                        detail: "三点分段曲线中点阻尼系数必须位于 0.0..=1.0",
                    });
                }
            }
            DampingCurveKind::Linear | DampingCurveKind::Quadratic | DampingCurveKind::SCurve => {}
        }
        Ok(())
    }

    pub fn damping_factor_for_depth(&self, depth: f64) -> Result<f64, HalfDampError> {
        self.validate()?;
        if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
            return Err(HalfDampError::InvalidCurveParameter {
                detail: "归一化踏板深度必须位于 0.0..=1.0",
            });
        }
        let sustain_ratio = match self.kind {
            DampingCurveKind::Linear => depth,
            DampingCurveKind::Quadratic => depth * depth,
            DampingCurveKind::Exponential { steepness } => {
                let denom = steepness.exp() - 1.0;
                if denom <= 0.0 {
                    depth
                } else {
                    ((steepness * depth).exp() - 1.0) / denom
                }
            }
            DampingCurveKind::SCurve => depth * depth * (3.0 - 2.0 * depth),
            DampingCurveKind::PiecewiseThreePoint {
                mid_cc,
                mid_damping,
            } => {
                let mid_depth = f64::from(mid_cc) / f64::from(MAX_MIDI_VALUE);
                let mid_sustain = 1.0 - mid_damping;
                if depth <= mid_depth {
                    mid_sustain * (depth / mid_depth)
                } else {
                    mid_sustain + (1.0 - mid_sustain) * ((depth - mid_depth) / (1.0 - mid_depth))
                }
            }
        };
        Ok((1.0 - sustain_ratio).clamp(0.0, 1.0))
    }

    pub fn evaluate(
        &self,
        cc_value: u8,
        active_zone: PedalZone,
    ) -> Result<DampingSample, HalfDampError> {
        self.validate()?;
        let val = validate_cc_value(cc_value)?;
        let depth = normalized_pedal_depth(val)?;
        let damping_factor = self.damping_factor_for_depth(depth)?;
        let sustain_ratio = 1.0 - damping_factor;
        let release_ms =
            self.min_release_ms + (self.max_release_ms - self.min_release_ms) * sustain_ratio;
        let decay_rate_per_sec = 1000.0 / release_ms;
        Ok(DampingSample {
            cc_value: val,
            normalized_depth: depth,
            zone: active_zone,
            damping_factor,
            release_ms,
            decay_rate_per_sec,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct VoiceId {
    pub channel: u8,
    pub note: u8,
}

impl VoiceId {
    pub fn new(channel: u8, note: u8) -> Result<Self, HalfDampError> {
        Ok(Self {
            channel: validate_channel(channel)?,
            note: validate_note(note)?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceState {
    Idle,
    KeyHeld,
    PedalSustained,
    HalfDamped,
    Releasing,
}

impl VoiceState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::KeyHeld => "按键保持",
            Self::PedalSustained => "踏板延音",
            Self::HalfDamped => "半踏阻尼",
            Self::Releasing => "释放中",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceRecord {
    pub id: VoiceId,
    pub velocity: u8,
    pub state: VoiceState,
    pub last_note_on_tick: u64,
    pub last_state_change_tick: u64,
    pub effective_damping: f64,
    pub effective_release_ms: f64,
    pub retrigger_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatchPedalMode {
    Ignore,
    CatchAllReleasing,
    CatchWithinTicks { max_elapsed_ticks: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct HalfDampConfig {
    pub curve: DampingCurveSpec,
    pub catch_pedal: CatchPedalMode,
    pub max_polyphony: usize,
    pub sample_rate_hz: u32,
    pub ppq: u32,
}

impl Default for HalfDampConfig {
    fn default() -> Self {
        Self {
            curve: DampingCurveSpec::default(),
            catch_pedal: CatchPedalMode::CatchWithinTicks {
                max_elapsed_ticks: u64::from(DEFAULT_PPQ) / 2,
            },
            max_polyphony: DEFAULT_MAX_POLYPHONY,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            ppq: DEFAULT_PPQ,
        }
    }
}

impl HalfDampConfig {
    pub fn validate(&self) -> Result<(), HalfDampError> {
        self.curve.validate()?;
        if self.sample_rate_hz == 0 {
            return Err(HalfDampError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if self.max_polyphony == 0 || self.max_polyphony > 512 {
            return Err(HalfDampError::InvalidMaxPolyphony {
                value: self.max_polyphony,
            });
        }
        if self.ppq == 0 {
            return Err(HalfDampError::InvalidCurveParameter {
                detail: "时间基准 PPQ 必须大于 0",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SustainPedalEvent {
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
        tick: u64,
        sample_pos: u64,
    },
    NoteOff {
        channel: u8,
        note: u8,
        velocity: u8,
        tick: u64,
        sample_pos: u64,
    },
    SustainCc {
        channel: u8,
        value: u8,
        tick: u64,
        sample_pos: u64,
    },
    AllSoundOff {
        channel: u8,
        tick: u64,
        sample_pos: u64,
    },
    ResetAllControllers {
        channel: u8,
        tick: u64,
        sample_pos: u64,
    },
    AllNotesOff {
        channel: u8,
        tick: u64,
        sample_pos: u64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPedalState {
    pub tracker: HysteresisTracker,
    pub held_keys: BTreeSet<u8>,
    pub last_damping: DampingSample,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MachineSnapshot {
    pub active_voice_count: usize,
    pub key_held_count: usize,
    pub sustained_count: usize,
    pub half_damped_count: usize,
    pub releasing_count: usize,
    pub total_stolen_voices: u64,
    pub total_caught_voices: u64,
    pub total_retriggers: u64,
    pub last_tick: u64,
    pub channel_zones: BTreeMap<u8, PedalZone>,
    pub voices: Vec<VoiceRecord>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PolyphonicHalfDampMachine {
    config: HalfDampConfig,
    channels: BTreeMap<u8, ChannelPedalState>,
    voices: BTreeMap<VoiceId, VoiceRecord>,
    last_tick: u64,
    total_stolen_voices: u64,
    total_caught_voices: u64,
    total_retriggers: u64,
}

impl PolyphonicHalfDampMachine {
    pub fn new(config: HalfDampConfig) -> Result<Self, HalfDampError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            voices: BTreeMap::new(),
            last_tick: 0,
            total_stolen_voices: 0,
            total_caught_voices: 0,
            total_retriggers: 0,
        })
    }

    pub fn config(&self) -> &HalfDampConfig {
        &self.config
    }

    pub fn channel_zone(&self, channel: u8) -> Result<PedalZone, HalfDampError> {
        let ch = validate_channel(channel)?;
        Ok(self
            .channels
            .get(&ch)
            .map(|state| state.tracker.current_zone())
            .unwrap_or(PedalZone::Released))
    }

    pub fn voice(&self, channel: u8, note: u8) -> Result<Option<&VoiceRecord>, HalfDampError> {
        let id = VoiceId::new(channel, note)?;
        Ok(self.voices.get(&id))
    }

    pub fn process_event(
        &mut self,
        event: SustainPedalEvent,
    ) -> Result<Option<PedalTransition>, HalfDampError> {
        let tick = match event {
            SustainPedalEvent::NoteOn { tick, .. }
            | SustainPedalEvent::NoteOff { tick, .. }
            | SustainPedalEvent::SustainCc { tick, .. }
            | SustainPedalEvent::AllSoundOff { tick, .. }
            | SustainPedalEvent::ResetAllControllers { tick, .. }
            | SustainPedalEvent::AllNotesOff { tick, .. } => tick,
        };
        if tick < self.last_tick {
            return Err(HalfDampError::InvalidTimeTick {
                current: self.last_tick,
                incoming: tick,
            });
        }
        self.last_tick = tick;

        match event {
            SustainPedalEvent::NoteOn {
                channel,
                note,
                velocity,
                tick,
                sample_pos: _,
            } => {
                let ch = validate_channel(channel)?;
                let nt = validate_note(note)?;
                let vel = validate_velocity(velocity)?;
                if vel == 0 {
                    self.handle_note_off(ch, nt, tick)?;
                } else {
                    self.handle_note_on(ch, nt, vel, tick)?;
                }
                Ok(None)
            }
            SustainPedalEvent::NoteOff {
                channel,
                note,
                velocity,
                tick,
                sample_pos: _,
            } => {
                let ch = validate_channel(channel)?;
                let nt = validate_note(note)?;
                validate_velocity(velocity)?;
                self.handle_note_off(ch, nt, tick)?;
                Ok(None)
            }
            SustainPedalEvent::SustainCc {
                channel,
                value,
                tick,
                sample_pos,
            } => {
                let ch = validate_channel(channel)?;
                let val = validate_cc_value(value)?;
                let transition = self.handle_sustain_cc(ch, val, tick, sample_pos)?;
                Ok(Some(transition))
            }
            SustainPedalEvent::AllSoundOff {
                channel,
                tick: _,
                sample_pos: _,
            } => {
                let ch = validate_channel(channel)?;
                self.handle_all_sound_off(ch);
                Ok(None)
            }
            SustainPedalEvent::ResetAllControllers {
                channel,
                tick,
                sample_pos,
            } => {
                let ch = validate_channel(channel)?;
                self.handle_reset_all_controllers(ch, tick, sample_pos)?;
                Ok(None)
            }
            SustainPedalEvent::AllNotesOff {
                channel,
                tick,
                sample_pos: _,
            } => {
                let ch = validate_channel(channel)?;
                self.handle_all_notes_off(ch, tick)?;
                Ok(None)
            }
        }
    }

    pub fn finalize_releasing(&mut self) -> usize {
        let mut removed = 0usize;
        let ids: Vec<VoiceId> = self
            .voices
            .iter()
            .filter(|(_, record)| {
                record.state == VoiceState::Releasing || record.state == VoiceState::Idle
            })
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            self.voices.remove(&id);
            removed = removed.saturating_add(1);
        }
        removed
    }

    pub fn snapshot(&self) -> MachineSnapshot {
        let mut key_held_count = 0usize;
        let mut sustained_count = 0usize;
        let mut half_damped_count = 0usize;
        let mut releasing_count = 0usize;
        let mut voices = Vec::with_capacity(self.voices.len());
        for record in self.voices.values() {
            match record.state {
                VoiceState::Idle => {}
                VoiceState::KeyHeld => key_held_count = key_held_count.saturating_add(1),
                VoiceState::PedalSustained => sustained_count = sustained_count.saturating_add(1),
                VoiceState::HalfDamped => half_damped_count = half_damped_count.saturating_add(1),
                VoiceState::Releasing => releasing_count = releasing_count.saturating_add(1),
            }
            voices.push(record.clone());
        }
        let mut channel_zones = BTreeMap::new();
        for (ch, state) in &self.channels {
            channel_zones.insert(*ch, state.tracker.current_zone());
        }
        MachineSnapshot {
            active_voice_count: voices.len(),
            key_held_count,
            sustained_count,
            half_damped_count,
            releasing_count,
            total_stolen_voices: self.total_stolen_voices,
            total_caught_voices: self.total_caught_voices,
            total_retriggers: self.total_retriggers,
            last_tick: self.last_tick,
            channel_zones,
            voices,
        }
    }

    fn ensure_channel_state(
        &mut self,
        channel: u8,
    ) -> Result<&mut ChannelPedalState, HalfDampError> {
        if !self.channels.contains_key(&channel) {
            let tracker = HysteresisTracker::new(self.config.curve.thresholds)?;
            let last_damping = self.config.curve.evaluate(0, PedalZone::Released)?;
            self.channels.insert(
                channel,
                ChannelPedalState {
                    tracker,
                    held_keys: BTreeSet::new(),
                    last_damping,
                },
            );
        }
        self.channels
            .get_mut(&channel)
            .ok_or(HalfDampError::InvalidMidiChannel { channel })
    }

    fn steal_oldest_if_needed(&mut self, incoming_id: VoiceId) {
        if self.voices.contains_key(&incoming_id) {
            return;
        }
        if self.voices.len() < self.config.max_polyphony {
            return;
        }
        let victim = self
            .voices
            .iter()
            .min_by_key(|(id, rec)| {
                let priority = match rec.state {
                    VoiceState::Idle => 0u8,
                    VoiceState::Releasing => 1u8,
                    VoiceState::HalfDamped => 2u8,
                    VoiceState::PedalSustained => 3u8,
                    VoiceState::KeyHeld => 4u8,
                };
                (
                    priority,
                    rec.last_state_change_tick,
                    rec.last_note_on_tick,
                    id.channel,
                    id.note,
                )
            })
            .map(|(id, _)| *id);
        if let Some(victim_id) = victim {
            self.voices.remove(&victim_id);
            if let Some(ch_state) = self.channels.get_mut(&victim_id.channel) {
                ch_state.held_keys.remove(&victim_id.note);
            }
            self.total_stolen_voices = self.total_stolen_voices.saturating_add(1);
        }
    }

    fn handle_note_on(
        &mut self,
        channel: u8,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<(), HalfDampError> {
        let damping = self.ensure_channel_state(channel)?.last_damping;
        let id = VoiceId { channel, note };
        self.steal_oldest_if_needed(id);
        if let Some(ch_state) = self.channels.get_mut(&channel) {
            ch_state.held_keys.insert(note);
        }
        if let Some(existing) = self.voices.get_mut(&id) {
            existing.velocity = velocity;
            existing.state = VoiceState::KeyHeld;
            existing.last_note_on_tick = tick;
            existing.last_state_change_tick = tick;
            existing.effective_damping = damping.damping_factor;
            existing.effective_release_ms = damping.release_ms;
            existing.retrigger_count = existing.retrigger_count.saturating_add(1);
            self.total_retriggers = self.total_retriggers.saturating_add(1);
        } else {
            self.voices.insert(
                id,
                VoiceRecord {
                    id,
                    velocity,
                    state: VoiceState::KeyHeld,
                    last_note_on_tick: tick,
                    last_state_change_tick: tick,
                    effective_damping: damping.damping_factor,
                    effective_release_ms: damping.release_ms,
                    retrigger_count: 0,
                },
            );
        }
        Ok(())
    }

    fn handle_note_off(&mut self, channel: u8, note: u8, tick: u64) -> Result<(), HalfDampError> {
        let (zone, damping) = {
            let ch_state = self.ensure_channel_state(channel)?;
            ch_state.held_keys.remove(&note);
            (ch_state.tracker.current_zone(), ch_state.last_damping)
        };
        let id = VoiceId { channel, note };
        if let Some(record) = self.voices.get_mut(&id) {
            let next_state = match zone {
                PedalZone::Released => VoiceState::Releasing,
                PedalZone::HalfPedal => VoiceState::HalfDamped,
                PedalZone::FullSustain => VoiceState::PedalSustained,
            };
            record.state = next_state;
            record.last_state_change_tick = tick;
            record.effective_damping = damping.damping_factor;
            record.effective_release_ms = damping.release_ms;
        }
        Ok(())
    }

    fn handle_sustain_cc(
        &mut self,
        channel: u8,
        value: u8,
        tick: u64,
        sample_pos: u64,
    ) -> Result<PedalTransition, HalfDampError> {
        let (transition, damping) = {
            let curve = self.config.curve;
            let ch_state = self.ensure_channel_state(channel)?;
            let tr = ch_state.tracker.update(value, sample_pos)?;
            let damp = curve.evaluate(value, tr.next_zone)?;
            ch_state.last_damping = damp;
            (tr, damp)
        };
        let catch_mode = self.config.catch_pedal;
        let held_snapshot: BTreeSet<u8> = self
            .channels
            .get(&channel)
            .map(|s| s.held_keys.clone())
            .unwrap_or_default();

        for (id, record) in self.voices.iter_mut() {
            if id.channel != channel {
                continue;
            }
            record.effective_damping = damping.damping_factor;
            record.effective_release_ms = damping.release_ms;
            if held_snapshot.contains(&id.note) {
                continue;
            }
            match (record.state, damping.zone) {
                (VoiceState::PedalSustained, PedalZone::HalfPedal) => {
                    record.state = VoiceState::HalfDamped;
                    record.last_state_change_tick = tick;
                }
                (VoiceState::PedalSustained, PedalZone::Released)
                | (VoiceState::HalfDamped, PedalZone::Released) => {
                    record.state = VoiceState::Releasing;
                    record.last_state_change_tick = tick;
                }
                (VoiceState::HalfDamped, PedalZone::FullSustain) => {
                    record.state = VoiceState::PedalSustained;
                    record.last_state_change_tick = tick;
                }
                (VoiceState::Releasing, PedalZone::HalfPedal)
                | (VoiceState::Releasing, PedalZone::FullSustain) => {
                    let should_catch = match catch_mode {
                        CatchPedalMode::Ignore => false,
                        CatchPedalMode::CatchAllReleasing => true,
                        CatchPedalMode::CatchWithinTicks { max_elapsed_ticks } => {
                            tick.saturating_sub(record.last_state_change_tick) <= max_elapsed_ticks
                        }
                    };
                    if should_catch {
                        record.state = if damping.zone == PedalZone::FullSustain {
                            VoiceState::PedalSustained
                        } else {
                            VoiceState::HalfDamped
                        };
                        record.last_state_change_tick = tick;
                        self.total_caught_voices = self.total_caught_voices.saturating_add(1);
                    }
                }
                _ => {}
            }
        }
        Ok(transition)
    }

    fn handle_all_sound_off(&mut self, channel: u8) {
        if let Some(ch_state) = self.channels.get_mut(&channel) {
            ch_state.held_keys.clear();
        }
        let to_remove: Vec<VoiceId> = self
            .voices
            .keys()
            .filter(|id| id.channel == channel)
            .copied()
            .collect();
        for id in to_remove {
            self.voices.remove(&id);
        }
    }

    fn handle_all_notes_off(&mut self, channel: u8, tick: u64) -> Result<(), HalfDampError> {
        let (zone, damping) = {
            let ch_state = self.ensure_channel_state(channel)?;
            ch_state.held_keys.clear();
            (ch_state.tracker.current_zone(), ch_state.last_damping)
        };
        for (id, record) in self.voices.iter_mut() {
            if id.channel != channel {
                continue;
            }
            if record.state == VoiceState::KeyHeld {
                record.state = match zone {
                    PedalZone::Released => VoiceState::Releasing,
                    PedalZone::HalfPedal => VoiceState::HalfDamped,
                    PedalZone::FullSustain => VoiceState::PedalSustained,
                };
                record.last_state_change_tick = tick;
                record.effective_damping = damping.damping_factor;
                record.effective_release_ms = damping.release_ms;
            }
        }
        Ok(())
    }

    fn handle_reset_all_controllers(
        &mut self,
        channel: u8,
        tick: u64,
        sample_pos: u64,
    ) -> Result<(), HalfDampError> {
        let damping = self.config.curve.evaluate(0, PedalZone::Released)?;
        let held_snapshot: BTreeSet<u8> = {
            let ch_state = self.ensure_channel_state(channel)?;
            ch_state.tracker.reset(sample_pos);
            ch_state.last_damping = damping;
            ch_state.held_keys.clone()
        };
        for (id, record) in self.voices.iter_mut() {
            if id.channel != channel {
                continue;
            }
            record.effective_damping = damping.damping_factor;
            record.effective_release_ms = damping.release_ms;
            if !held_snapshot.contains(&id.note)
                && (record.state == VoiceState::PedalSustained
                    || record.state == VoiceState::HalfDamped)
            {
                record.state = VoiceState::Releasing;
                record.last_state_change_tick = tick;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
