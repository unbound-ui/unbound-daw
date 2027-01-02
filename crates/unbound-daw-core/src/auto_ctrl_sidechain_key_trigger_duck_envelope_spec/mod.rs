use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidechainDuckError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidIdentifierChar {
        field: &'static str,
        ch: char,
    },
    InvalidNumber {
        field: &'static str,
        detail: &'static str,
    },
    OutOfRange {
        field: &'static str,
        value: String,
        min: String,
        max: String,
    },
    InvalidFrequencyBand {
        high_pass_hz: String,
        low_pass_hz: String,
    },
    InvalidMidiRange {
        field: &'static str,
        min: u8,
        max: u8,
    },
    InvalidMidiChannelMask {
        mask: u16,
    },
    InvalidMidiCcNumber {
        cc: u8,
    },
    DuplicateTriggerSource {
        id: String,
    },
    DuplicateEnvelopeProfile {
        id: String,
    },
    DuplicateRoute {
        id: String,
    },
    TriggerSourceNotFound {
        id: String,
    },
    EnvelopeProfileNotFound {
        id: String,
    },
    RouteNotFound {
        id: String,
    },
    SourceReferencedByRoutes {
        id: String,
        count: usize,
    },
    ProfileReferencedByRoutes {
        id: String,
        count: usize,
    },
    RouteKindMismatch {
        route_id: String,
        detail: &'static str,
    },
    QuotaExceeded {
        resource: &'static str,
        limit: usize,
    },
    InvalidTimeStep {
        delta_ms: String,
    },
}

impl fmt::Display for SidechainDuckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "标识字段 {field} 不能为空")
            }
            Self::InvalidIdentifierChar { field, ch } => {
                write!(f, "标识字段 {field} 包含非法字符 '{ch}'")
            }
            Self::InvalidNumber { field, detail } => {
                write!(f, "数值字段 {field} 非法：{detail}")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(f, "字段 {field} 的值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidFrequencyBand {
                high_pass_hz,
                low_pass_hz,
            } => {
                write!(
                    f,
                    "键控滤波频段非法：高通 {high_pass_hz} Hz 必须低于低通 {low_pass_hz} Hz"
                )
            }
            Self::InvalidMidiRange { field, min, max } => {
                write!(
                    f,
                    "MIDI 范围字段 {field} 非法：最小值 {min} 大于最大值 {max} 或超过 127"
                )
            }
            Self::InvalidMidiChannelMask { mask } => {
                write!(f, "MIDI 通道掩码非法：{mask}（必须至少启用一个通道）")
            }
            Self::InvalidMidiCcNumber { cc } => {
                write!(f, "MIDI 控制器编号非法：{cc}（合法范围为 0..=127）")
            }
            Self::DuplicateTriggerSource { id } => {
                write!(f, "触发源标识已存在：{id}")
            }
            Self::DuplicateEnvelopeProfile { id } => {
                write!(f, "闪避包络配置标识已存在：{id}")
            }
            Self::DuplicateRoute { id } => {
                write!(f, "调制路由标识已存在：{id}")
            }
            Self::TriggerSourceNotFound { id } => {
                write!(f, "未找到指定的触发源：{id}")
            }
            Self::EnvelopeProfileNotFound { id } => {
                write!(f, "未找到指定的闪避包络配置：{id}")
            }
            Self::RouteNotFound { id } => {
                write!(f, "未找到指定的调制路由：{id}")
            }
            Self::SourceReferencedByRoutes { id, count } => {
                write!(f, "无法移除触发源 {id}：仍被 {count} 条路由引用")
            }
            Self::ProfileReferencedByRoutes { id, count } => {
                write!(f, "无法移除包络配置 {id}：仍被 {count} 条路由引用")
            }
            Self::RouteKindMismatch { route_id, detail } => {
                write!(f, "路由 {route_id} 配置不兼容：{detail}")
            }
            Self::QuotaExceeded { resource, limit } => {
                write!(f, "资源 {resource} 超出容量上限：{limit}")
            }
            Self::InvalidTimeStep { delta_ms } => {
                write!(f, "时间步进非法：{delta_ms} ms（必须为有限非负数）")
            }
        }
    }
}

impl Error for SidechainDuckError {}

fn validate_identifier(field: &'static str, raw: &str) -> Result<String, SidechainDuckError> {
    if raw.is_empty() {
        return Err(SidechainDuckError::EmptyIdentifier { field });
    }
    for ch in raw.chars() {
        if !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == ':' || ch == '.') {
            return Err(SidechainDuckError::InvalidIdentifierChar { field, ch });
        }
    }
    Ok(raw.to_string())
}

fn validate_finite(field: &'static str, value: f64) -> Result<f64, SidechainDuckError> {
    if !value.is_finite() {
        return Err(SidechainDuckError::InvalidNumber {
            field,
            detail: "必须为有限浮点数",
        });
    }
    Ok(value)
}

fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, SidechainDuckError> {
    let checked = validate_finite(field, value)?;
    if checked < min || checked > max {
        return Err(SidechainDuckError::OutOfRange {
            field,
            value: format!("{checked:.4}"),
            min: format!("{min:.4}"),
            max: format!("{max:.4}"),
        });
    }
    Ok(checked)
}

fn clamp01(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 1.0)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

fn fnv1a_str(hash: &mut u64, value: &str) {
    let len = value.len() as u64;
    fnv1a_update(hash, &len.to_le_bytes());
    fnv1a_update(hash, value.as_bytes());
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update(hash, &normalized.to_bits().to_le_bytes());
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TriggerSourceId(String);

impl TriggerSourceId {
    pub fn new(raw: &str) -> Result<Self, SidechainDuckError> {
        Ok(Self(validate_identifier("trigger_source_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EnvelopeProfileId(String);

impl EnvelopeProfileId {
    pub fn new(raw: &str) -> Result<Self, SidechainDuckError> {
        Ok(Self(validate_identifier("envelope_profile_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RouteId(String);

impl RouteId {
    pub fn new(raw: &str) -> Result<Self, SidechainDuckError> {
        Ok(Self(validate_identifier("route_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TargetParamId(String);

impl TargetParamId {
    pub fn new(raw: &str) -> Result<Self, SidechainDuckError> {
        Ok(Self(validate_identifier("target_param_id", raw)?))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyTriggerKind {
    AudioTransient,
    AudioRmsGate,
    MidiNoteOn,
    MidiNoteGate,
    MidiCcThreshold,
    TempoSyncPulse,
}

impl KeyTriggerKind {
    pub fn is_midi(self) -> bool {
        matches!(
            self,
            Self::MidiNoteOn | Self::MidiNoteGate | Self::MidiCcThreshold
        )
    }

    pub fn is_audio(self) -> bool {
        matches!(self, Self::AudioTransient | Self::AudioRmsGate)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTransient => "音频瞬态触发",
            Self::AudioRmsGate => "音频均方根门限",
            Self::MidiNoteOn => "MIDI 音符触发",
            Self::MidiNoteGate => "MIDI 音符门限",
            Self::MidiCcThreshold => "MIDI 控制器阈值",
            Self::TempoSyncPulse => "速度同步脉冲",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnvelopeCurveShape {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    SmoothStep,
    HoldStep,
}

impl EnvelopeCurveShape {
    pub fn evaluate(self, raw_t: f64) -> f64 {
        let t = clamp01(raw_t);
        match self {
            Self::Linear => t,
            Self::Exponential => t * t,
            Self::Logarithmic => {
                let inv = 1.0 - t;
                1.0 - inv * inv
            }
            Self::SCurve => {
                let smooth = t * t * (3.0 - 2.0 * t);
                smooth * smooth * (3.0 - 2.0 * smooth)
            }
            Self::SmoothStep => t * t * (3.0 - 2.0 * t),
            Self::HoldStep => {
                if t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::Exponential => 1,
            Self::Logarithmic => 2,
            Self::SCurve => 3,
            Self::SmoothStep => 4,
            Self::HoldStep => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RetriggerMode {
    RestartFromZero,
    ResumeFromCurrent,
    IgnoreWhileActive,
    ResetWithBlend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DuckPolarity {
    Attenuate,
    Boost,
    BipolarModulate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModulationCombineMode {
    Multiply,
    AddClamped,
    MinAttenuation,
    MaxMagnitude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MidiGateEdge {
    Rising,
    Falling,
    Retriggered,
    Ignored,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EnvelopeStage {
    Idle,
    PreDelay,
    Attack,
    Hold,
    Release,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyFilterBand {
    pub high_pass_enabled: bool,
    pub high_pass_hz: f64,
    pub low_pass_enabled: bool,
    pub low_pass_hz: f64,
}

impl KeyFilterBand {
    pub fn bypassed() -> Self {
        Self {
            high_pass_enabled: false,
            high_pass_hz: 20.0,
            low_pass_enabled: false,
            low_pass_hz: 20_000.0,
        }
    }

    pub fn validate(&self) -> Result<(), SidechainDuckError> {
        let hp = validate_range("high_pass_hz", self.high_pass_hz, 10.0, 20_000.0)?;
        let lp = validate_range("low_pass_hz", self.low_pass_hz, 20.0, 24_000.0)?;
        if self.high_pass_enabled && self.low_pass_enabled && hp >= lp {
            return Err(SidechainDuckError::InvalidFrequencyBand {
                high_pass_hz: format!("{hp:.1}"),
                low_pass_hz: format!("{lp:.1}"),
            });
        }
        Ok(())
    }

    pub fn allows_frequency(&self, freq_hz: f64) -> bool {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return false;
        }
        if self.high_pass_enabled && freq_hz < self.high_pass_hz {
            return false;
        }
        if self.low_pass_enabled && freq_hz > self.low_pass_hz {
            return false;
        }
        true
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioKeyDetectorSpec {
    pub threshold_db: f64,
    pub hysteresis_db: f64,
    pub lookahead_ms: f64,
    pub cooldown_ms: f64,
    pub peak_ceiling_db: f64,
    pub filter_band: KeyFilterBand,
}

impl AudioKeyDetectorSpec {
    pub fn validate(&self) -> Result<(), SidechainDuckError> {
        validate_range("threshold_db", self.threshold_db, -96.0, 6.0)?;
        validate_range("hysteresis_db", self.hysteresis_db, 0.0, 24.0)?;
        validate_range("lookahead_ms", self.lookahead_ms, 0.0, 50.0)?;
        validate_range("cooldown_ms", self.cooldown_ms, 0.0, 2_000.0)?;
        validate_range(
            "peak_ceiling_db",
            self.peak_ceiling_db,
            self.threshold_db,
            24.0,
        )?;
        self.filter_band.validate()
    }

    pub fn close_threshold_db(&self) -> f64 {
        self.threshold_db - self.hysteresis_db
    }

    pub fn strength_for_level_db(&self, level_db: f64) -> f64 {
        if !level_db.is_finite() || level_db <= self.threshold_db {
            return 0.0;
        }
        let span = (self.peak_ceiling_db - self.threshold_db).max(0.001);
        clamp01((level_db - self.threshold_db) / span)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidiGateFilterSpec {
    pub channel_mask: u16,
    pub min_note: u8,
    pub max_note: u8,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub cc_number: Option<u8>,
    pub cc_threshold: u8,
    pub cc_hysteresis: u8,
    pub retrigger_on_overlap: bool,
}

impl MidiGateFilterSpec {
    pub fn validate(&self) -> Result<(), SidechainDuckError> {
        if self.channel_mask == 0 {
            return Err(SidechainDuckError::InvalidMidiChannelMask {
                mask: self.channel_mask,
            });
        }
        if self.min_note > self.max_note || self.max_note > 127 {
            return Err(SidechainDuckError::InvalidMidiRange {
                field: "note",
                min: self.min_note,
                max: self.max_note,
            });
        }
        if self.min_velocity > self.max_velocity || self.max_velocity > 127 {
            return Err(SidechainDuckError::InvalidMidiRange {
                field: "velocity",
                min: self.min_velocity,
                max: self.max_velocity,
            });
        }
        if let Some(cc) = self.cc_number
            && cc > 127
        {
            return Err(SidechainDuckError::InvalidMidiCcNumber { cc });
        }
        if self.cc_threshold > 127 {
            return Err(SidechainDuckError::InvalidMidiCcNumber {
                cc: self.cc_threshold,
            });
        }
        if self.cc_hysteresis > 127 {
            return Err(SidechainDuckError::InvalidMidiCcNumber {
                cc: self.cc_hysteresis,
            });
        }
        Ok(())
    }

    pub fn matches_channel(&self, channel: u8) -> bool {
        if channel >= 16 {
            return false;
        }
        (self.channel_mask & (1u16 << channel)) != 0
    }

    pub fn matches_note(&self, note: u8) -> bool {
        note >= self.min_note && note <= self.max_note
    }

    pub fn matches_velocity(&self, velocity: u8) -> bool {
        velocity >= self.min_velocity && velocity <= self.max_velocity
    }

    pub fn cc_close_threshold(&self) -> u8 {
        self.cc_threshold.saturating_sub(self.cc_hysteresis)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TriggerSourceSpec {
    pub id: TriggerSourceId,
    pub label: String,
    pub kind: KeyTriggerKind,
    pub audio_detector: Option<AudioKeyDetectorSpec>,
    pub midi_filter: Option<MidiGateFilterSpec>,
    pub tempo_bpm: Option<f64>,
    pub sync_beats: Option<f64>,
}

impl TriggerSourceSpec {
    pub fn validate(&self) -> Result<(), SidechainDuckError> {
        if self.label.trim().is_empty() {
            return Err(SidechainDuckError::EmptyIdentifier {
                field: "trigger_source_label",
            });
        }
        if self.kind.is_audio() {
            match &self.audio_detector {
                Some(spec) => spec.validate()?,
                None => {
                    return Err(SidechainDuckError::InvalidNumber {
                        field: "audio_detector",
                        detail: "音频触发源必须提供音频检测器配置",
                    });
                }
            }
        }
        if self.kind.is_midi() {
            match &self.midi_filter {
                Some(spec) => spec.validate()?,
                None => {
                    return Err(SidechainDuckError::InvalidNumber {
                        field: "midi_filter",
                        detail: "MIDI 触发源必须提供 MIDI 门限过滤配置",
                    });
                }
            }
        }
        if self.kind == KeyTriggerKind::TempoSyncPulse {
            let bpm = match self.tempo_bpm {
                Some(v) => v,
                None => {
                    return Err(SidechainDuckError::InvalidNumber {
                        field: "tempo_bpm",
                        detail: "速度同步脉冲触发源必须提供 tempo_bpm",
                    });
                }
            };
            let beats = match self.sync_beats {
                Some(v) => v,
                None => {
                    return Err(SidechainDuckError::InvalidNumber {
                        field: "sync_beats",
                        detail: "速度同步脉冲触发源必须提供 sync_beats",
                    });
                }
            };
            validate_range("tempo_bpm", bpm, 20.0, 400.0)?;
            validate_range("sync_beats", beats, 0.0625, 32.0)?;
        }
        Ok(())
    }

    pub fn tempo_period_ms(&self) -> Option<f64> {
        let bpm = self.tempo_bpm?;
        let beats = self.sync_beats?;
        if bpm <= 0.0 || beats <= 0.0 {
            return None;
        }
        Some(60_000.0 / bpm * beats)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuckEnvelopeProfile {
    pub id: EnvelopeProfileId,
    pub label: String,
    pub depth: f64,
    pub polarity: DuckPolarity,
    pub pre_delay_ms: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub attack_curve: EnvelopeCurveShape,
    pub release_curve: EnvelopeCurveShape,
    pub retrigger_mode: RetriggerMode,
    pub one_shot: bool,
    pub mix_wet: f64,
}

impl DuckEnvelopeProfile {
    pub fn validate(&self) -> Result<(), SidechainDuckError> {
        if self.label.trim().is_empty() {
            return Err(SidechainDuckError::EmptyIdentifier {
                field: "envelope_profile_label",
            });
        }
        validate_range("depth", self.depth, 0.0, 1.0)?;
        validate_range("pre_delay_ms", self.pre_delay_ms, 0.0, 500.0)?;
        validate_range("attack_ms", self.attack_ms, 0.0, 5_000.0)?;
        validate_range("hold_ms", self.hold_ms, 0.0, 10_000.0)?;
        validate_range("release_ms", self.release_ms, 0.0, 20_000.0)?;
        validate_range("mix_wet", self.mix_wet, 0.0, 1.0)?;
        Ok(())
    }

    pub fn total_duration_ms(&self) -> f64 {
        self.pre_delay_ms + self.attack_ms + self.hold_ms + self.release_ms
    }

    pub fn effective_modulation(&self, envelope_value: f64, trigger_strength: f64) -> f64 {
        let env = clamp01(envelope_value);
        let strength = clamp01(trigger_strength);
        let scaled = env * strength * self.depth * self.mix_wet;
        match self.polarity {
            DuckPolarity::Attenuate => (1.0 - scaled).clamp(0.0, 1.0),
            DuckPolarity::Boost => (1.0 + scaled).clamp(1.0, 2.0),
            DuckPolarity::BipolarModulate => (scaled * 2.0 - 1.0).clamp(-1.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum MidiGateEvent {
    NoteOn {
        channel: u8,
        note: u8,
        velocity: u8,
        timestamp_ms: f64,
    },
    NoteOff {
        channel: u8,
        note: u8,
        timestamp_ms: f64,
    },
    ControlChange {
        channel: u8,
        cc: u8,
        value: u8,
        timestamp_ms: f64,
    },
    AllNotesOff {
        channel: Option<u8>,
        timestamp_ms: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct GateEvaluationResult {
    pub edge: MidiGateEdge,
    pub gate_open: bool,
    pub strength: f64,
    pub active_note_count: usize,
    pub timestamp_ms: f64,
}

#[derive(Debug, Clone, Default)]
pub struct MidiGateState {
    held_notes: BTreeMap<(u8, u8), u8>,
    cc_open: BTreeMap<(u8, u8), bool>,
    last_strength: f64,
}

impl MidiGateState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn active_note_count(&self) -> usize {
        self.held_notes.len()
    }

    pub fn is_open(&self) -> bool {
        !self.held_notes.is_empty() || self.cc_open.values().any(|flag| *flag)
    }

    pub fn last_strength(&self) -> f64 {
        self.last_strength
    }

    pub fn process(
        &mut self,
        filter: &MidiGateFilterSpec,
        event: &MidiGateEvent,
    ) -> GateEvaluationResult {
        let was_open = self.is_open();
        match event {
            MidiGateEvent::NoteOn {
                channel,
                note,
                velocity,
                timestamp_ms,
            } => {
                if *velocity == 0 {
                    return self.handle_note_off(filter, *channel, *note, *timestamp_ms, was_open);
                }
                if !filter.matches_channel(*channel)
                    || !filter.matches_note(*note)
                    || !filter.matches_velocity(*velocity)
                {
                    return GateEvaluationResult {
                        edge: MidiGateEdge::Ignored,
                        gate_open: was_open,
                        strength: self.last_strength,
                        active_note_count: self.held_notes.len(),
                        timestamp_ms: *timestamp_ms,
                    };
                }
                let strength = clamp01(f64::from(*velocity) / 127.0);
                self.held_notes.insert((*channel, *note), *velocity);
                self.last_strength = strength;
                let edge = if !was_open {
                    MidiGateEdge::Rising
                } else if filter.retrigger_on_overlap {
                    MidiGateEdge::Retriggered
                } else {
                    MidiGateEdge::Ignored
                };
                GateEvaluationResult {
                    edge,
                    gate_open: true,
                    strength,
                    active_note_count: self.held_notes.len(),
                    timestamp_ms: *timestamp_ms,
                }
            }
            MidiGateEvent::NoteOff {
                channel,
                note,
                timestamp_ms,
            } => self.handle_note_off(filter, *channel, *note, *timestamp_ms, was_open),
            MidiGateEvent::ControlChange {
                channel,
                cc,
                value,
                timestamp_ms,
            } => {
                if !filter.matches_channel(*channel) || filter.cc_number != Some(*cc) {
                    return GateEvaluationResult {
                        edge: MidiGateEdge::Ignored,
                        gate_open: was_open,
                        strength: self.last_strength,
                        active_note_count: self.held_notes.len(),
                        timestamp_ms: *timestamp_ms,
                    };
                }
                let key = (*channel, *cc);
                let prev = self.cc_open.get(&key).copied().unwrap_or(false);
                let next = if prev {
                    *value > filter.cc_close_threshold()
                } else {
                    *value >= filter.cc_threshold
                };
                self.cc_open.insert(key, next);
                let now_open = self.is_open();
                let strength = if next {
                    clamp01(f64::from(*value) / 127.0)
                } else {
                    0.0
                };
                if next {
                    self.last_strength = strength;
                }
                let edge = match (was_open, now_open) {
                    (false, true) => MidiGateEdge::Rising,
                    (true, false) => MidiGateEdge::Falling,
                    _ => MidiGateEdge::Ignored,
                };
                GateEvaluationResult {
                    edge,
                    gate_open: now_open,
                    strength,
                    active_note_count: self.held_notes.len(),
                    timestamp_ms: *timestamp_ms,
                }
            }
            MidiGateEvent::AllNotesOff {
                channel,
                timestamp_ms,
            } => {
                match channel {
                    Some(target_ch) => {
                        self.held_notes.retain(|(ch, _), _| ch != target_ch);
                        self.cc_open.retain(|(ch, _), _| ch != target_ch);
                    }
                    None => {
                        self.held_notes.clear();
                        self.cc_open.clear();
                    }
                }
                let now_open = self.is_open();
                let edge = if was_open && !now_open {
                    MidiGateEdge::Falling
                } else {
                    MidiGateEdge::Ignored
                };
                GateEvaluationResult {
                    edge,
                    gate_open: now_open,
                    strength: if now_open { self.last_strength } else { 0.0 },
                    active_note_count: self.held_notes.len(),
                    timestamp_ms: *timestamp_ms,
                }
            }
        }
    }

    fn handle_note_off(
        &mut self,
        filter: &MidiGateFilterSpec,
        channel: u8,
        note: u8,
        timestamp_ms: f64,
        was_open: bool,
    ) -> GateEvaluationResult {
        if !filter.matches_channel(channel) || !filter.matches_note(note) {
            return GateEvaluationResult {
                edge: MidiGateEdge::Ignored,
                gate_open: was_open,
                strength: self.last_strength,
                active_note_count: self.held_notes.len(),
                timestamp_ms,
            };
        }
        self.held_notes.remove(&(channel, note));
        let now_open = self.is_open();
        let edge = if was_open && !now_open {
            MidiGateEdge::Falling
        } else {
            MidiGateEdge::Ignored
        };
        GateEvaluationResult {
            edge,
            gate_open: now_open,
            strength: if now_open { self.last_strength } else { 0.0 },
            active_note_count: self.held_notes.len(),
            timestamp_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioFrameProbe {
    pub level_db: f64,
    pub dominant_freq_hz: f64,
    pub timestamp_ms: f64,
}

#[derive(Debug, Clone, Default)]
pub struct AudioKeyState {
    gate_open: bool,
    last_trigger_ms: Option<f64>,
    last_strength: f64,
}

impl AudioKeyState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_open(&self) -> bool {
        self.gate_open
    }

    pub fn process(
        &mut self,
        spec: &AudioKeyDetectorSpec,
        probe: &AudioFrameProbe,
    ) -> GateEvaluationResult {
        if !spec.filter_band.allows_frequency(probe.dominant_freq_hz) {
            return GateEvaluationResult {
                edge: MidiGateEdge::Ignored,
                gate_open: self.gate_open,
                strength: self.last_strength,
                active_note_count: usize::from(self.gate_open),
                timestamp_ms: probe.timestamp_ms,
            };
        }
        let in_cooldown = match self.last_trigger_ms {
            Some(last_ms) => (probe.timestamp_ms - last_ms) < spec.cooldown_ms,
            None => false,
        };
        if !self.gate_open {
            if probe.level_db >= spec.threshold_db && !in_cooldown {
                let strength = spec.strength_for_level_db(probe.level_db).max(0.05);
                self.gate_open = true;
                self.last_trigger_ms = Some(probe.timestamp_ms);
                self.last_strength = strength;
                return GateEvaluationResult {
                    edge: MidiGateEdge::Rising,
                    gate_open: true,
                    strength,
                    active_note_count: 1,
                    timestamp_ms: probe.timestamp_ms,
                };
            }
            return GateEvaluationResult {
                edge: MidiGateEdge::Ignored,
                gate_open: false,
                strength: 0.0,
                active_note_count: 0,
                timestamp_ms: probe.timestamp_ms,
            };
        }
        if probe.level_db <= spec.close_threshold_db() {
            self.gate_open = false;
            self.last_strength = 0.0;
            return GateEvaluationResult {
                edge: MidiGateEdge::Falling,
                gate_open: false,
                strength: 0.0,
                active_note_count: 0,
                timestamp_ms: probe.timestamp_ms,
            };
        }
        GateEvaluationResult {
            edge: MidiGateEdge::Ignored,
            gate_open: true,
            strength: self.last_strength,
            active_note_count: 1,
            timestamp_ms: probe.timestamp_ms,
        }
    }
}

#[derive(Debug, Clone)]
pub struct DuckEnvelopeEngine {
    profile: DuckEnvelopeProfile,
    stage: EnvelopeStage,
    stage_elapsed_ms: f64,
    current_value: f64,
    release_start_value: f64,
    attack_start_value: f64,
    trigger_strength: f64,
    trigger_count: u64,
}

impl DuckEnvelopeEngine {
    pub fn new(profile: DuckEnvelopeProfile) -> Result<Self, SidechainDuckError> {
        profile.validate()?;
        Ok(Self {
            profile,
            stage: EnvelopeStage::Idle,
            stage_elapsed_ms: 0.0,
            current_value: 0.0,
            release_start_value: 0.0,
            attack_start_value: 0.0,
            trigger_strength: 1.0,
            trigger_count: 0,
        })
    }

    pub fn stage(&self) -> EnvelopeStage {
        self.stage
    }

    pub fn current_value(&self) -> f64 {
        self.current_value
    }

    pub fn trigger_count(&self) -> u64 {
        self.trigger_count
    }

    pub fn current_modulation(&self) -> f64 {
        self.profile
            .effective_modulation(self.current_value, self.trigger_strength)
    }

    pub fn trigger(&mut self, strength: f64) {
        let clamped_strength = clamp01(strength);
        if self.stage != EnvelopeStage::Idle {
            match self.profile.retrigger_mode {
                RetriggerMode::IgnoreWhileActive => return,
                RetriggerMode::RestartFromZero => {
                    self.current_value = 0.0;
                    self.attack_start_value = 0.0;
                }
                RetriggerMode::ResumeFromCurrent => {
                    self.attack_start_value = self.current_value;
                }
                RetriggerMode::ResetWithBlend => {
                    self.attack_start_value = self.current_value * 0.5;
                    self.current_value = self.attack_start_value;
                }
            }
        } else {
            self.attack_start_value = 0.0;
            self.current_value = 0.0;
        }
        self.trigger_strength = clamped_strength;
        self.stage_elapsed_ms = 0.0;
        self.trigger_count = self.trigger_count.saturating_add(1);
        if self.profile.pre_delay_ms > 0.0 {
            self.stage = EnvelopeStage::PreDelay;
        } else if self.profile.attack_ms > 0.0 {
            self.stage = EnvelopeStage::Attack;
        } else {
            self.current_value = 1.0;
            self.stage = EnvelopeStage::Hold;
        }
    }

    pub fn release(&mut self) {
        if self.profile.one_shot
            || self.stage == EnvelopeStage::Idle
            || self.stage == EnvelopeStage::Release
        {
            return;
        }
        self.release_start_value = self.current_value;
        self.stage_elapsed_ms = 0.0;
        if self.profile.release_ms <= 0.0 {
            self.current_value = 0.0;
            self.stage = EnvelopeStage::Idle;
        } else {
            self.stage = EnvelopeStage::Release;
        }
    }

    pub fn advance(&mut self, delta_ms: f64) -> Result<f64, SidechainDuckError> {
        if !delta_ms.is_finite() || delta_ms < 0.0 {
            return Err(SidechainDuckError::InvalidTimeStep {
                delta_ms: format!("{delta_ms}"),
            });
        }
        let mut remaining = delta_ms;
        let mut guard: usize = 0;
        while remaining > 0.0 && self.stage != EnvelopeStage::Idle && guard < 16 {
            guard += 1;
            match self.stage {
                EnvelopeStage::Idle => break,
                EnvelopeStage::PreDelay => {
                    let left = (self.profile.pre_delay_ms - self.stage_elapsed_ms).max(0.0);
                    if remaining < left {
                        self.stage_elapsed_ms += remaining;
                        remaining = 0.0;
                    } else {
                        remaining -= left;
                        self.stage_elapsed_ms = 0.0;
                        if self.profile.attack_ms > 0.0 {
                            self.stage = EnvelopeStage::Attack;
                        } else {
                            self.current_value = 1.0;
                            self.stage = EnvelopeStage::Hold;
                        }
                    }
                }
                EnvelopeStage::Attack => {
                    let dur = self.profile.attack_ms.max(0.0);
                    if dur <= 0.0 {
                        self.current_value = 1.0;
                        self.stage_elapsed_ms = 0.0;
                        self.stage = EnvelopeStage::Hold;
                        continue;
                    }
                    let left = (dur - self.stage_elapsed_ms).max(0.0);
                    if remaining < left {
                        self.stage_elapsed_ms += remaining;
                        let ratio = clamp01(self.stage_elapsed_ms / dur);
                        let shaped = self.profile.attack_curve.evaluate(ratio);
                        self.current_value =
                            self.attack_start_value + (1.0 - self.attack_start_value) * shaped;
                        remaining = 0.0;
                    } else {
                        remaining -= left;
                        self.current_value = 1.0;
                        self.stage_elapsed_ms = 0.0;
                        self.stage = EnvelopeStage::Hold;
                    }
                }
                EnvelopeStage::Hold => {
                    let left = (self.profile.hold_ms - self.stage_elapsed_ms).max(0.0);
                    if remaining < left {
                        self.stage_elapsed_ms += remaining;
                        self.current_value = 1.0;
                        remaining = 0.0;
                    } else {
                        remaining -= left;
                        self.stage_elapsed_ms = 0.0;
                        self.release_start_value = 1.0;
                        if self.profile.release_ms > 0.0 {
                            self.stage = EnvelopeStage::Release;
                        } else {
                            self.current_value = 0.0;
                            self.stage = EnvelopeStage::Idle;
                        }
                    }
                }
                EnvelopeStage::Release => {
                    let dur = self.profile.release_ms.max(0.0);
                    if dur <= 0.0 {
                        self.current_value = 0.0;
                        self.stage_elapsed_ms = 0.0;
                        self.stage = EnvelopeStage::Idle;
                        continue;
                    }
                    let left = (dur - self.stage_elapsed_ms).max(0.0);
                    if remaining < left {
                        self.stage_elapsed_ms += remaining;
                        let ratio = clamp01(self.stage_elapsed_ms / dur);
                        let shaped = self.profile.release_curve.evaluate(ratio);
                        self.current_value = self.release_start_value * (1.0 - shaped);
                        remaining = 0.0;
                    } else {
                        remaining -= left;
                        self.current_value = 0.0;
                        self.stage_elapsed_ms = 0.0;
                        self.stage = EnvelopeStage::Idle;
                    }
                }
            }
        }
        Ok(self.current_modulation())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationRoute {
    pub id: RouteId,
    pub source_id: TriggerSourceId,
    pub profile_id: EnvelopeProfileId,
    pub target_param: TargetParamId,
    pub priority: i32,
    pub amount: f64,
    pub combine_mode: ModulationCombineMode,
    pub enabled: bool,
    pub invert_output: bool,
}

impl ModulationRoute {
    pub fn validate(&self) -> Result<(), SidechainDuckError> {
        validate_range("route_amount", self.amount, 0.0, 2.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingAuditReport {
    pub total_sources: usize,
    pub total_profiles: usize,
    pub total_routes: usize,
    pub enabled_routes: usize,
    pub midi_routes: usize,
    pub audio_routes: usize,
    pub tempo_routes: usize,
    pub priority_conflicts: BTreeSet<String>,
    pub snapshot_digest: u64,
}

impl RoutingAuditReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "触发源 {} 个，包络配置 {} 个，路由 {} 条（启用 {} 条，MIDI {} / 音频 {} / 速度同步 {}），优先级冲突 {} 项，校验指纹 {:016x}",
            self.total_sources,
            self.total_profiles,
            self.total_routes,
            self.enabled_routes,
            self.midi_routes,
            self.audio_routes,
            self.tempo_routes,
            self.priority_conflicts.len(),
            self.snapshot_digest
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingMatrixLimits {
    pub max_sources: usize,
    pub max_profiles: usize,
    pub max_routes: usize,
}

impl Default for RoutingMatrixLimits {
    fn default() -> Self {
        Self {
            max_sources: 256,
            max_profiles: 256,
            max_routes: 1024,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SidechainRoutingMatrix {
    limits: RoutingMatrixLimits,
    sources: BTreeMap<TriggerSourceId, TriggerSourceSpec>,
    profiles: BTreeMap<EnvelopeProfileId, DuckEnvelopeProfile>,
    routes: BTreeMap<RouteId, ModulationRoute>,
}

impl SidechainRoutingMatrix {
    pub fn new(limits: RoutingMatrixLimits) -> Self {
        Self {
            limits,
            sources: BTreeMap::new(),
            profiles: BTreeMap::new(),
            routes: BTreeMap::new(),
        }
    }

    pub fn with_defaults() -> Self {
        Self::new(RoutingMatrixLimits::default())
    }

    pub fn register_source(&mut self, spec: TriggerSourceSpec) -> Result<(), SidechainDuckError> {
        spec.validate()?;
        if self.sources.contains_key(&spec.id) {
            return Err(SidechainDuckError::DuplicateTriggerSource {
                id: spec.id.as_str().to_string(),
            });
        }
        if self.sources.len() >= self.limits.max_sources {
            return Err(SidechainDuckError::QuotaExceeded {
                resource: "trigger_sources",
                limit: self.limits.max_sources,
            });
        }
        self.sources.insert(spec.id.clone(), spec);
        Ok(())
    }

    pub fn register_profile(
        &mut self,
        profile: DuckEnvelopeProfile,
    ) -> Result<(), SidechainDuckError> {
        profile.validate()?;
        if self.profiles.contains_key(&profile.id) {
            return Err(SidechainDuckError::DuplicateEnvelopeProfile {
                id: profile.id.as_str().to_string(),
            });
        }
        if self.profiles.len() >= self.limits.max_profiles {
            return Err(SidechainDuckError::QuotaExceeded {
                resource: "envelope_profiles",
                limit: self.limits.max_profiles,
            });
        }
        self.profiles.insert(profile.id.clone(), profile);
        Ok(())
    }

    pub fn register_route(&mut self, route: ModulationRoute) -> Result<(), SidechainDuckError> {
        route.validate()?;
        if self.routes.contains_key(&route.id) {
            return Err(SidechainDuckError::DuplicateRoute {
                id: route.id.as_str().to_string(),
            });
        }
        if self.routes.len() >= self.limits.max_routes {
            return Err(SidechainDuckError::QuotaExceeded {
                resource: "modulation_routes",
                limit: self.limits.max_routes,
            });
        }
        let source = self.sources.get(&route.source_id).ok_or_else(|| {
            SidechainDuckError::TriggerSourceNotFound {
                id: route.source_id.as_str().to_string(),
            }
        })?;
        let profile = self.profiles.get(&route.profile_id).ok_or_else(|| {
            SidechainDuckError::EnvelopeProfileNotFound {
                id: route.profile_id.as_str().to_string(),
            }
        })?;
        if source.kind == KeyTriggerKind::MidiNoteGate && profile.one_shot {
            return Err(SidechainDuckError::RouteKindMismatch {
                route_id: route.id.as_str().to_string(),
                detail: "MIDI 音符门限触发源不能绑定 one_shot 单次包络配置",
            });
        }
        self.routes.insert(route.id.clone(), route);
        Ok(())
    }

    pub fn remove_source(
        &mut self,
        id: &TriggerSourceId,
    ) -> Result<TriggerSourceSpec, SidechainDuckError> {
        let count = self.routes.values().filter(|r| &r.source_id == id).count();
        if count > 0 {
            return Err(SidechainDuckError::SourceReferencedByRoutes {
                id: id.as_str().to_string(),
                count,
            });
        }
        self.sources
            .remove(id)
            .ok_or_else(|| SidechainDuckError::TriggerSourceNotFound {
                id: id.as_str().to_string(),
            })
    }

    pub fn remove_profile(
        &mut self,
        id: &EnvelopeProfileId,
    ) -> Result<DuckEnvelopeProfile, SidechainDuckError> {
        let count = self.routes.values().filter(|r| &r.profile_id == id).count();
        if count > 0 {
            return Err(SidechainDuckError::ProfileReferencedByRoutes {
                id: id.as_str().to_string(),
                count,
            });
        }
        self.profiles
            .remove(id)
            .ok_or_else(|| SidechainDuckError::EnvelopeProfileNotFound {
                id: id.as_str().to_string(),
            })
    }

    pub fn remove_route(&mut self, id: &RouteId) -> Result<ModulationRoute, SidechainDuckError> {
        self.routes
            .remove(id)
            .ok_or_else(|| SidechainDuckError::RouteNotFound {
                id: id.as_str().to_string(),
            })
    }

    pub fn routes_for_target(&self, target: &TargetParamId) -> Vec<&ModulationRoute> {
        let mut matched: Vec<&ModulationRoute> = self
            .routes
            .values()
            .filter(|r| r.enabled && &r.target_param == target)
            .collect();
        matched.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| a.id.cmp(&b.id)));
        matched
    }

    pub fn combine_target_output(
        &self,
        target: &TargetParamId,
        route_values: &BTreeMap<RouteId, f64>,
    ) -> f64 {
        let ordered = self.routes_for_target(target);
        if ordered.is_empty() {
            return 1.0;
        }
        let mut acc = 1.0;
        let mut initialized = false;
        for route in ordered {
            let raw = route_values.get(&route.id).copied().unwrap_or(1.0);
            let mut val = if route.invert_output {
                (2.0 - raw).clamp(0.0, 2.0)
            } else {
                raw
            };
            val *= route.amount;
            if !initialized {
                acc = val;
                initialized = true;
                continue;
            }
            acc = match route.combine_mode {
                ModulationCombineMode::Multiply => acc * val,
                ModulationCombineMode::AddClamped => (acc + val).clamp(-1.0, 2.0),
                ModulationCombineMode::MinAttenuation => acc.min(val),
                ModulationCombineMode::MaxMagnitude => {
                    if (val - 1.0).abs() > (acc - 1.0).abs() {
                        val
                    } else {
                        acc
                    }
                }
            };
        }
        acc
    }

    pub fn digest(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        fnv1a_str(&mut hash, "SIDECHAIN_DUCK_V1");
        for (id, src) in &self.sources {
            fnv1a_str(&mut hash, id.as_str());
            fnv1a_str(&mut hash, src.label.as_str());
            fnv1a_str(&mut hash, src.kind.label_zh());
        }
        for (id, prof) in &self.profiles {
            fnv1a_str(&mut hash, id.as_str());
            fnv1a_f64(&mut hash, prof.depth);
            fnv1a_f64(&mut hash, prof.pre_delay_ms);
            fnv1a_f64(&mut hash, prof.attack_ms);
            fnv1a_f64(&mut hash, prof.hold_ms);
            fnv1a_f64(&mut hash, prof.release_ms);
            fnv1a_update(
                &mut hash,
                &[prof.attack_curve.code(), prof.release_curve.code()],
            );
        }
        for (id, route) in &self.routes {
            fnv1a_str(&mut hash, id.as_str());
            fnv1a_str(&mut hash, route.source_id.as_str());
            fnv1a_str(&mut hash, route.profile_id.as_str());
            fnv1a_str(&mut hash, route.target_param.as_str());
            fnv1a_update(&mut hash, &route.priority.to_le_bytes());
            fnv1a_f64(&mut hash, route.amount);
            fnv1a_update(
                &mut hash,
                &[u8::from(route.enabled), u8::from(route.invert_output)],
            );
        }
        hash
    }

    pub fn audit(&self) -> RoutingAuditReport {
        let mut enabled_routes = 0usize;
        let mut midi_routes = 0usize;
        let mut audio_routes = 0usize;
        let mut tempo_routes = 0usize;
        let mut seen_priority: BTreeMap<(String, i32), usize> = BTreeMap::new();
        let mut priority_conflicts = BTreeSet::new();

        for route in self.routes.values() {
            if route.enabled {
                enabled_routes += 1;
                let key = (route.target_param.as_str().to_string(), route.priority);
                let entry = seen_priority.entry(key.clone()).or_insert(0);
                *entry += 1;
                if *entry > 1 {
                    priority_conflicts.insert(format!("{}:p{}", key.0, key.1));
                }
            }
            if let Some(src) = self.sources.get(&route.source_id) {
                if src.kind.is_midi() {
                    midi_routes += 1;
                } else if src.kind.is_audio() {
                    audio_routes += 1;
                } else {
                    tempo_routes += 1;
                }
            }
        }

        RoutingAuditReport {
            total_sources: self.sources.len(),
            total_profiles: self.profiles.len(),
            total_routes: self.routes.len(),
            enabled_routes,
            midi_routes,
            audio_routes,
            tempo_routes,
            priority_conflicts,
            snapshot_digest: self.digest(),
        }
    }
}

#[cfg(test)]
mod tests;
