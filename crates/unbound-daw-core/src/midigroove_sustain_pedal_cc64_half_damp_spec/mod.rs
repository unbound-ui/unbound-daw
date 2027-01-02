use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_PPQ: u32 = 960;
const CC64_NUMBER: u8 = 64;
const CC64_MAX_VALUE: u8 = 127;
const MIDI_MAX_CHANNEL: u8 = 15;
const MIDI_MAX_NOTE: u8 = 127;
const HALF_DAMP_LUT_SIZE: usize = 64;
const DEFAULT_OFF_MAX: u8 = 31;
const DEFAULT_FULL_MIN: u8 = 96;
const DEFAULT_HYSTERESIS: u8 = 4;
const DEFAULT_RELEASE_FADE_TICKS: u64 = 120;

pub fn default_ppq() -> u32 {
    DEFAULT_PPQ
}

pub fn cc64_controller_number() -> u8 {
    CC64_NUMBER
}

pub fn half_damp_lut_size() -> usize {
    HALF_DAMP_LUT_SIZE
}

#[derive(Debug, Clone, PartialEq)]
pub enum SustainPedalError {
    InvalidChannel {
        channel: u8,
    },
    InvalidNote {
        note: u8,
    },
    InvalidCcNumber {
        cc_number: u8,
    },
    InvalidCcValue {
        value: u8,
    },
    InvalidThresholdOrder {
        off_max: u8,
        full_min: u8,
    },
    InvalidHysteresis {
        hysteresis: u8,
    },
    InvalidDampingRange {
        min_damp: f64,
        max_damp: f64,
    },
    InvalidTickOrder {
        current_tick: u64,
        previous_tick: u64,
    },
    InvalidReleaseTicks {
        ticks: u64,
    },
    NonFiniteNumber {
        value: f64,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidSustainScale {
        scale: f64,
    },
}

impl fmt::Display for SustainPedalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号超出范围: {channel}（有效范围 0..=15）")
            }
            Self::InvalidNote { note } => {
                write!(f, "MIDI 音高编号超出范围: {note}（有效范围 0..=127）")
            }
            Self::InvalidCcNumber { cc_number } => {
                write!(f, "控制器编号无效: {cc_number}（仅支持 CC64 延音踏板）")
            }
            Self::InvalidCcValue { value } => {
                write!(f, "CC64 踏板数值超出范围: {value}（有效范围 0..=127）")
            }
            Self::InvalidThresholdOrder { off_max, full_min } => {
                write!(
                    f,
                    "踏板阈值顺序无效: 松踏上限 {off_max} 必须小于全踩下限 {full_min}"
                )
            }
            Self::InvalidHysteresis { hysteresis } => {
                write!(f, "踏板迟滞宽度超出合理范围: {hysteresis}")
            }
            Self::InvalidDampingRange { min_damp, max_damp } => {
                write!(
                    f,
                    "阻尼区间无效: 最小阻尼 {min_damp} 与最大阻尼 {max_damp} 须满足 0.0 <= 最小 <= 最大 <= 1.0"
                )
            }
            Self::InvalidTickOrder {
                current_tick,
                previous_tick,
            } => {
                write!(
                    f,
                    "事件时间戳回退: 当前 {current_tick} 小于上一时刻 {previous_tick}"
                )
            }
            Self::InvalidReleaseTicks { ticks } => {
                write!(f, "释放淡出时长无效: {ticks}（必须大于 0）")
            }
            Self::NonFiniteNumber { value } => {
                write!(f, "检测到非有限数值: {value}")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "PPQ 时间基准无效: {ppq}（有效范围 1..=9600）")
            }
            Self::InvalidSustainScale { scale } => {
                write!(f, "延音缩放系数无效: {scale}（必须为有限且非负数值）")
            }
        }
    }
}

impl std::error::Error for SustainPedalError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalZone {
    Released,
    HalfDamper,
    FullSustain,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HalfDampCurve {
    Linear,
    Quadratic,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetriggerPolicy {
    HoldPrevious,
    CutAndRestart,
    LayerOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceSustainState {
    ActiveHeld,
    SustainedByPedal,
    HalfDamped,
    Releasing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReleaseReason {
    PedalReleased,
    NoteOffWithoutPedal,
    RetriggerCut,
    AllNotesOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PedalNoteKey {
    pub channel: u8,
    pub note: u8,
}

impl PedalNoteKey {
    pub fn new(channel: u8, note: u8) -> Result<Self, SustainPedalError> {
        validate_channel(channel)?;
        validate_note(note)?;
        Ok(Self { channel, note })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalThresholdConfig {
    pub off_max: u8,
    pub full_min: u8,
    pub hysteresis: u8,
    pub curve: HalfDampCurve,
    pub min_damping_ratio: f64,
    pub max_damping_ratio: f64,
    pub release_fade_ticks: u64,
    pub retrigger_policy: RetriggerPolicy,
}

impl Default for PedalThresholdConfig {
    fn default() -> Self {
        Self {
            off_max: DEFAULT_OFF_MAX,
            full_min: DEFAULT_FULL_MIN,
            hysteresis: DEFAULT_HYSTERESIS,
            curve: HalfDampCurve::SCurve,
            min_damping_ratio: 0.08,
            max_damping_ratio: 0.92,
            release_fade_ticks: DEFAULT_RELEASE_FADE_TICKS,
            retrigger_policy: RetriggerPolicy::HoldPrevious,
        }
    }
}

impl PedalThresholdConfig {
    pub fn validate(&self) -> Result<(), SustainPedalError> {
        if self.off_max >= self.full_min || self.full_min > CC64_MAX_VALUE {
            return Err(SustainPedalError::InvalidThresholdOrder {
                off_max: self.off_max,
                full_min: self.full_min,
            });
        }
        let span = self.full_min.saturating_sub(self.off_max);
        if self.hysteresis >= span / 2 && span > 1 {
            return Err(SustainPedalError::InvalidHysteresis {
                hysteresis: self.hysteresis,
            });
        }
        if !self.min_damping_ratio.is_finite() {
            return Err(SustainPedalError::NonFiniteNumber {
                value: self.min_damping_ratio,
            });
        }
        if !self.max_damping_ratio.is_finite() {
            return Err(SustainPedalError::NonFiniteNumber {
                value: self.max_damping_ratio,
            });
        }
        if self.min_damping_ratio < 0.0
            || self.max_damping_ratio > 1.0
            || self.min_damping_ratio > self.max_damping_ratio
        {
            return Err(SustainPedalError::InvalidDampingRange {
                min_damp: self.min_damping_ratio,
                max_damp: self.max_damping_ratio,
            });
        }
        if self.release_fade_ticks == 0 {
            return Err(SustainPedalError::InvalidReleaseTicks {
                ticks: self.release_fade_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SustainPedalEvent {
    pub tick: u64,
    pub channel: u8,
    pub cc_number: u8,
    pub value: u8,
}

impl SustainPedalEvent {
    pub fn new(tick: u64, channel: u8, value: u8) -> Result<Self, SustainPedalError> {
        validate_channel(channel)?;
        validate_cc_value(value)?;
        Ok(Self {
            tick,
            channel,
            cc_number: CC64_NUMBER,
            value,
        })
    }

    pub fn validate(&self) -> Result<(), SustainPedalError> {
        validate_channel(self.channel)?;
        if self.cc_number != CC64_NUMBER {
            return Err(SustainPedalError::InvalidCcNumber {
                cc_number: self.cc_number,
            });
        }
        validate_cc_value(self.value)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceRecord {
    pub key: PedalNoteKey,
    pub note_on_tick: u64,
    pub note_off_tick: Option<u64>,
    pub velocity: u8,
    pub state: VoiceSustainState,
    pub retrigger_count: u32,
    pub damping_ratio: f64,
    pub release_start_tick: Option<u64>,
    pub release_end_tick: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReleaseAction {
    pub key: PedalNoteKey,
    pub start_tick: u64,
    pub end_tick: u64,
    pub damping_ratio: f64,
    pub reason: ReleaseReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SustainTransition {
    pub key: PedalNoteKey,
    pub tick: u64,
    pub from_state: VoiceSustainState,
    pub to_state: VoiceSustainState,
    pub damping_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelPedalState {
    pub channel: u8,
    pub raw_value: u8,
    pub zone: PedalZone,
    pub damping_ratio: f64,
    pub last_tick: u64,
}

impl ChannelPedalState {
    fn new(channel: u8) -> Self {
        Self {
            channel,
            raw_value: 0,
            zone: PedalZone::Released,
            damping_ratio: 1.0,
            last_tick: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SustainSpecSummary {
    pub active_voices: usize,
    pub sustained_voices: usize,
    pub half_damped_voices: usize,
    pub releasing_voices: usize,
    pub total_retriggers: u32,
    pub max_damping_seen: f64,
}

pub fn validate_channel(channel: u8) -> Result<(), SustainPedalError> {
    if channel > MIDI_MAX_CHANNEL {
        return Err(SustainPedalError::InvalidChannel { channel });
    }
    Ok(())
}

pub fn validate_note(note: u8) -> Result<(), SustainPedalError> {
    if note > MIDI_MAX_NOTE {
        return Err(SustainPedalError::InvalidNote { note });
    }
    Ok(())
}

pub fn validate_cc_value(value: u8) -> Result<(), SustainPedalError> {
    if value > CC64_MAX_VALUE {
        return Err(SustainPedalError::InvalidCcValue { value });
    }
    Ok(())
}

pub fn classify_zone(value: u8, prev_zone: PedalZone, config: &PedalThresholdConfig) -> PedalZone {
    let off_enter = config.off_max;
    let off_exit = config.off_max.saturating_add(config.hysteresis);
    let full_enter = config.full_min;
    let full_exit = config.full_min.saturating_sub(config.hysteresis);

    match prev_zone {
        PedalZone::Released => {
            if value >= full_enter {
                PedalZone::FullSustain
            } else if value > off_exit {
                PedalZone::HalfDamper
            } else {
                PedalZone::Released
            }
        }
        PedalZone::HalfDamper => {
            if value <= off_enter {
                PedalZone::Released
            } else if value >= full_enter {
                PedalZone::FullSustain
            } else {
                PedalZone::HalfDamper
            }
        }
        PedalZone::FullSustain => {
            if value <= off_enter {
                PedalZone::Released
            } else if value < full_exit {
                PedalZone::HalfDamper
            } else {
                PedalZone::FullSustain
            }
        }
    }
}

pub fn compute_damping_ratio(
    value: u8,
    config: &PedalThresholdConfig,
) -> Result<f64, SustainPedalError> {
    validate_cc_value(value)?;
    config.validate()?;

    if value <= config.off_max {
        return Ok(1.0);
    }
    if value >= config.full_min {
        return Ok(0.0);
    }

    let span = f64::from(config.full_min - config.off_max);
    let raw_norm = f64::from(value - config.off_max) / span;
    let shaped = match config.curve {
        HalfDampCurve::Linear => raw_norm,
        HalfDampCurve::Quadratic => raw_norm * raw_norm,
        HalfDampCurve::SCurve => raw_norm * raw_norm * (3.0 - 2.0 * raw_norm),
    };
    let inverted = 1.0 - shaped;
    let mapped =
        config.min_damping_ratio + inverted * (config.max_damping_ratio - config.min_damping_ratio);
    Ok(mapped.clamp(config.min_damping_ratio, config.max_damping_ratio))
}

pub fn sample_half_damp_lut(
    config: &PedalThresholdConfig,
) -> Result<[f64; HALF_DAMP_LUT_SIZE], SustainPedalError> {
    config.validate()?;
    let mut table = [0.0_f64; HALF_DAMP_LUT_SIZE];
    let denom = (HALF_DAMP_LUT_SIZE - 1) as f64;
    let mut idx = 0usize;
    while idx < HALF_DAMP_LUT_SIZE {
        let cc_float = (idx as f64) * f64::from(CC64_MAX_VALUE) / denom;
        let cc_val = (cc_float.round() as u8).min(CC64_MAX_VALUE);
        table[idx] = compute_damping_ratio(cc_val, config)?;
        idx += 1;
    }
    Ok(table)
}

pub fn scale_tick_from_ppq(
    raw_tick: u64,
    source_ppq: u32,
    target_ppq: u32,
) -> Result<u64, SustainPedalError> {
    if source_ppq == 0 || source_ppq > 9600 {
        return Err(SustainPedalError::InvalidPpq { ppq: source_ppq });
    }
    if target_ppq == 0 || target_ppq > 9600 {
        return Err(SustainPedalError::InvalidPpq { ppq: target_ppq });
    }
    let numerator = u128::from(raw_tick) * u128::from(target_ppq);
    let denom = u128::from(source_ppq);
    let rounded = (numerator + denom / 2) / denom;
    u64::try_from(rounded).map_err(|_| SustainPedalError::InvalidPpq { ppq: target_ppq })
}

pub fn effective_release_ticks(
    base_ticks: u64,
    damping_ratio: f64,
) -> Result<u64, SustainPedalError> {
    if base_ticks == 0 {
        return Err(SustainPedalError::InvalidReleaseTicks { ticks: base_ticks });
    }
    if !damping_ratio.is_finite() || !(0.0..=1.0).contains(&damping_ratio) {
        return Err(SustainPedalError::InvalidSustainScale {
            scale: damping_ratio,
        });
    }
    let speed_factor = 1.0 + 3.0 * (1.0 - damping_ratio);
    let scaled = (base_ticks as f64) * speed_factor;
    Ok(scaled.round().max(1.0) as u64)
}

pub struct SustainPedalEngine {
    config: PedalThresholdConfig,
    channels: BTreeMap<u8, ChannelPedalState>,
    voices: BTreeMap<PedalNoteKey, VoiceRecord>,
    history: Vec<SustainTransition>,
    pending_releases: Vec<ReleaseAction>,
    tracked_notes: BTreeSet<PedalNoteKey>,
    ppq: u32,
}

impl SustainPedalEngine {
    pub fn new(config: PedalThresholdConfig) -> Result<Self, SustainPedalError> {
        config.validate()?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            voices: BTreeMap::new(),
            history: Vec::new(),
            pending_releases: Vec::new(),
            tracked_notes: BTreeSet::new(),
            ppq: DEFAULT_PPQ,
        })
    }

    pub fn config(&self) -> &PedalThresholdConfig {
        &self.config
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn set_ppq(&mut self, ppq: u32) -> Result<(), SustainPedalError> {
        if ppq == 0 || ppq > 9600 {
            return Err(SustainPedalError::InvalidPpq { ppq });
        }
        self.ppq = ppq;
        Ok(())
    }

    pub fn channel_state(&self, channel: u8) -> Option<&ChannelPedalState> {
        self.channels.get(&channel)
    }

    pub fn voice(&self, key: PedalNoteKey) -> Option<&VoiceRecord> {
        self.voices.get(&key)
    }

    pub fn history(&self) -> &[SustainTransition] {
        &self.history
    }

    pub fn pending_releases(&self) -> &[ReleaseAction] {
        &self.pending_releases
    }

    pub fn drain_releases(&mut self) -> Vec<ReleaseAction> {
        core::mem::take(&mut self.pending_releases)
    }

    pub fn process_cc64(
        &mut self,
        event: SustainPedalEvent,
    ) -> Result<Vec<SustainTransition>, SustainPedalError> {
        event.validate()?;

        let ch_state = self
            .channels
            .entry(event.channel)
            .or_insert_with(|| ChannelPedalState::new(event.channel));
        if event.tick < ch_state.last_tick {
            return Err(SustainPedalError::InvalidTickOrder {
                current_tick: event.tick,
                previous_tick: ch_state.last_tick,
            });
        }

        let new_zone = classify_zone(event.value, ch_state.zone, &self.config);
        let new_damping = compute_damping_ratio(event.value, &self.config)?;
        ch_state.raw_value = event.value;
        ch_state.zone = new_zone;
        ch_state.damping_ratio = new_damping;
        ch_state.last_tick = event.tick;

        let keys: Vec<PedalNoteKey> = self
            .voices
            .keys()
            .copied()
            .filter(|k| k.channel == event.channel)
            .collect();

        let mut transitions = Vec::new();
        for key in keys {
            let Some(record) = self.voices.get_mut(&key) else {
                continue;
            };
            let prev = record.state;
            match new_zone {
                PedalZone::Released => {
                    if prev == VoiceSustainState::SustainedByPedal
                        || prev == VoiceSustainState::HalfDamped
                    {
                        let end_tick = event.tick.saturating_add(effective_release_ticks(
                            self.config.release_fade_ticks,
                            1.0,
                        )?);
                        record.state = VoiceSustainState::Releasing;
                        record.damping_ratio = 1.0;
                        record.release_start_tick = Some(event.tick);
                        record.release_end_tick = Some(end_tick);
                        let tr = SustainTransition {
                            key,
                            tick: event.tick,
                            from_state: prev,
                            to_state: VoiceSustainState::Releasing,
                            damping_ratio: 1.0,
                        };
                        self.history.push(tr.clone());
                        transitions.push(tr);
                        self.pending_releases.push(ReleaseAction {
                            key,
                            start_tick: event.tick,
                            end_tick,
                            damping_ratio: 1.0,
                            reason: ReleaseReason::PedalReleased,
                        });
                    }
                }
                PedalZone::HalfDamper => {
                    if prev == VoiceSustainState::SustainedByPedal {
                        record.state = VoiceSustainState::HalfDamped;
                        record.damping_ratio = new_damping;
                        let tr = SustainTransition {
                            key,
                            tick: event.tick,
                            from_state: prev,
                            to_state: VoiceSustainState::HalfDamped,
                            damping_ratio: new_damping,
                        };
                        self.history.push(tr.clone());
                        transitions.push(tr);
                    } else if prev == VoiceSustainState::HalfDamped {
                        record.damping_ratio = new_damping;
                    }
                }
                PedalZone::FullSustain => {
                    if prev == VoiceSustainState::HalfDamped {
                        record.state = VoiceSustainState::SustainedByPedal;
                        record.damping_ratio = 0.0;
                        let tr = SustainTransition {
                            key,
                            tick: event.tick,
                            from_state: prev,
                            to_state: VoiceSustainState::SustainedByPedal,
                            damping_ratio: 0.0,
                        };
                        self.history.push(tr.clone());
                        transitions.push(tr);
                    }
                }
            }
        }
        Ok(transitions)
    }

    pub fn note_on(
        &mut self,
        tick: u64,
        channel: u8,
        note: u8,
        velocity: u8,
    ) -> Result<Vec<SustainTransition>, SustainPedalError> {
        let key = PedalNoteKey::new(channel, note)?;
        let ch_state = self
            .channels
            .entry(channel)
            .or_insert_with(|| ChannelPedalState::new(channel));
        if tick < ch_state.last_tick {
            return Err(SustainPedalError::InvalidTickOrder {
                current_tick: tick,
                previous_tick: ch_state.last_tick,
            });
        }
        ch_state.last_tick = tick;
        let pedal_damping = ch_state.damping_ratio;

        if velocity == 0 {
            return self.note_off(tick, channel, note);
        }

        let mut transitions = Vec::new();
        if let Some(existing) = self.voices.get_mut(&key) {
            let prev = existing.state;
            existing.retrigger_count = existing.retrigger_count.saturating_add(1);
            match self.config.retrigger_policy {
                RetriggerPolicy::HoldPrevious => {
                    existing.velocity = velocity;
                    existing.note_on_tick = tick;
                    existing.note_off_tick = None;
                    existing.release_start_tick = None;
                    existing.release_end_tick = None;
                    existing.state = VoiceSustainState::ActiveHeld;
                    existing.damping_ratio = pedal_damping.min(existing.damping_ratio);
                }
                RetriggerPolicy::CutAndRestart => {
                    let cut_end = tick.saturating_add(1);
                    self.pending_releases.push(ReleaseAction {
                        key,
                        start_tick: tick,
                        end_tick: cut_end,
                        damping_ratio: 1.0,
                        reason: ReleaseReason::RetriggerCut,
                    });
                    existing.velocity = velocity;
                    existing.note_on_tick = tick;
                    existing.note_off_tick = None;
                    existing.release_start_tick = None;
                    existing.release_end_tick = None;
                    existing.state = VoiceSustainState::ActiveHeld;
                    existing.damping_ratio = 0.0;
                }
                RetriggerPolicy::LayerOverlap => {
                    existing.velocity = existing.velocity.max(velocity);
                    existing.note_on_tick = tick;
                    existing.note_off_tick = None;
                    existing.release_start_tick = None;
                    existing.release_end_tick = None;
                    existing.state = VoiceSustainState::ActiveHeld;
                    existing.damping_ratio = (existing.damping_ratio + pedal_damping) * 0.5;
                }
            }
            if prev != VoiceSustainState::ActiveHeld {
                let tr = SustainTransition {
                    key,
                    tick,
                    from_state: prev,
                    to_state: VoiceSustainState::ActiveHeld,
                    damping_ratio: existing.damping_ratio,
                };
                self.history.push(tr.clone());
                transitions.push(tr);
            }
        } else {
            let record = VoiceRecord {
                key,
                note_on_tick: tick,
                note_off_tick: None,
                velocity,
                state: VoiceSustainState::ActiveHeld,
                retrigger_count: 0,
                damping_ratio: 0.0,
                release_start_tick: None,
                release_end_tick: None,
            };
            self.voices.insert(key, record);
            self.tracked_notes.insert(key);
        }
        Ok(transitions)
    }

    pub fn note_off(
        &mut self,
        tick: u64,
        channel: u8,
        note: u8,
    ) -> Result<Vec<SustainTransition>, SustainPedalError> {
        let key = PedalNoteKey::new(channel, note)?;
        let ch_state = self
            .channels
            .entry(channel)
            .or_insert_with(|| ChannelPedalState::new(channel));
        if tick < ch_state.last_tick {
            return Err(SustainPedalError::InvalidTickOrder {
                current_tick: tick,
                previous_tick: ch_state.last_tick,
            });
        }
        ch_state.last_tick = tick;
        let zone = ch_state.zone;
        let damping = ch_state.damping_ratio;

        let mut transitions = Vec::new();
        let Some(record) = self.voices.get_mut(&key) else {
            return Ok(transitions);
        };
        let prev = record.state;
        record.note_off_tick = Some(tick);

        match zone {
            PedalZone::FullSustain => {
                if prev == VoiceSustainState::ActiveHeld {
                    record.state = VoiceSustainState::SustainedByPedal;
                    record.damping_ratio = 0.0;
                    let tr = SustainTransition {
                        key,
                        tick,
                        from_state: prev,
                        to_state: VoiceSustainState::SustainedByPedal,
                        damping_ratio: 0.0,
                    };
                    self.history.push(tr.clone());
                    transitions.push(tr);
                }
            }
            PedalZone::HalfDamper => {
                if prev == VoiceSustainState::ActiveHeld {
                    record.state = VoiceSustainState::HalfDamped;
                    record.damping_ratio = damping;
                    let tr = SustainTransition {
                        key,
                        tick,
                        from_state: prev,
                        to_state: VoiceSustainState::HalfDamped,
                        damping_ratio: damping,
                    };
                    self.history.push(tr.clone());
                    transitions.push(tr);
                }
            }
            PedalZone::Released => {
                if prev != VoiceSustainState::Releasing {
                    let end_tick = tick.saturating_add(effective_release_ticks(
                        self.config.release_fade_ticks,
                        1.0,
                    )?);
                    record.state = VoiceSustainState::Releasing;
                    record.damping_ratio = 1.0;
                    record.release_start_tick = Some(tick);
                    record.release_end_tick = Some(end_tick);
                    let tr = SustainTransition {
                        key,
                        tick,
                        from_state: prev,
                        to_state: VoiceSustainState::Releasing,
                        damping_ratio: 1.0,
                    };
                    self.history.push(tr.clone());
                    transitions.push(tr);
                    self.pending_releases.push(ReleaseAction {
                        key,
                        start_tick: tick,
                        end_tick,
                        damping_ratio: 1.0,
                        reason: ReleaseReason::NoteOffWithoutPedal,
                    });
                }
            }
        }
        Ok(transitions)
    }

    pub fn all_notes_off(
        &mut self,
        tick: u64,
        channel: u8,
    ) -> Result<Vec<ReleaseAction>, SustainPedalError> {
        validate_channel(channel)?;
        let keys: Vec<PedalNoteKey> = self
            .voices
            .keys()
            .copied()
            .filter(|k| k.channel == channel)
            .collect();
        let mut actions = Vec::new();
        for key in keys {
            let Some(record) = self.voices.get_mut(&key) else {
                continue;
            };
            let prev = record.state;
            if prev == VoiceSustainState::Releasing {
                continue;
            }
            let end_tick = tick.saturating_add(effective_release_ticks(
                self.config.release_fade_ticks,
                1.0,
            )?);
            record.state = VoiceSustainState::Releasing;
            record.damping_ratio = 1.0;
            record.release_start_tick = Some(tick);
            record.release_end_tick = Some(end_tick);
            let tr = SustainTransition {
                key,
                tick,
                from_state: prev,
                to_state: VoiceSustainState::Releasing,
                damping_ratio: 1.0,
            };
            self.history.push(tr);
            let action = ReleaseAction {
                key,
                start_tick: tick,
                end_tick,
                damping_ratio: 1.0,
                reason: ReleaseReason::AllNotesOff,
            };
            self.pending_releases.push(action.clone());
            actions.push(action);
        }
        Ok(actions)
    }

    pub fn collect_sustained_notes(&self, channel: u8) -> BTreeSet<u8> {
        let mut notes = BTreeSet::new();
        for (key, rec) in &self.voices {
            if key.channel == channel
                && (rec.state == VoiceSustainState::SustainedByPedal
                    || rec.state == VoiceSustainState::HalfDamped)
            {
                notes.insert(key.note);
            }
        }
        notes
    }

    pub fn prune_released_before(&mut self, tick: u64) -> usize {
        let to_remove: Vec<PedalNoteKey> = self
            .voices
            .iter()
            .filter_map(|(k, v)| match (v.state, v.release_end_tick) {
                (VoiceSustainState::Releasing, Some(end)) if end <= tick => Some(*k),
                _ => None,
            })
            .collect();
        let count = to_remove.len();
        for key in to_remove {
            self.voices.remove(&key);
            self.tracked_notes.remove(&key);
        }
        count
    }

    pub fn summary(&self) -> SustainSpecSummary {
        let mut active_voices = 0usize;
        let mut sustained_voices = 0usize;
        let mut half_damped_voices = 0usize;
        let mut releasing_voices = 0usize;
        let mut total_retriggers = 0u32;
        let mut max_damping_seen = 0.0_f64;

        for rec in self.voices.values() {
            match rec.state {
                VoiceSustainState::ActiveHeld => active_voices += 1,
                VoiceSustainState::SustainedByPedal => sustained_voices += 1,
                VoiceSustainState::HalfDamped => half_damped_voices += 1,
                VoiceSustainState::Releasing => releasing_voices += 1,
            }
            total_retriggers = total_retriggers.saturating_add(rec.retrigger_count);
            if rec.damping_ratio > max_damping_seen {
                max_damping_seen = rec.damping_ratio;
            }
        }

        SustainSpecSummary {
            active_voices,
            sustained_voices,
            half_damped_voices,
            releasing_voices,
            total_retriggers,
            max_damping_seen,
        }
    }
}

#[cfg(test)]
mod tests;
