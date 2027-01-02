use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CANONICAL_PPQ: u64 = 960;
const MAX_SUPPORTED_PPQ: u32 = 9600;
const MIN_SUBDIVISION_COUNT: u8 = 1;
const MAX_SUBDIVISION_COUNT: u8 = 64;
const MIN_GATE_RATIO_PERMILLE: u16 = 50;
const MAX_GATE_RATIO_PERMILLE: u16 = 1000;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MIN_TENSION_PERMILLE: i16 = 100;
const MAX_TENSION_PERMILLE: i16 = 950;
const MAX_HUMANIZE_TIMING_TICKS: u16 = 240;
const MAX_HUMANIZE_VELOCITY_DELTA: u8 = 48;
const MAX_GRID_STEP_TICKS: u64 = CANONICAL_PPQ * 4;
const MIN_GRID_STEP_TICKS: u64 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RatchetSubdivisionKind {
    Uniform { count: u8 },
    Triplet { beats_count: u8 },
    Accelerando { count: u8, tension_permille: i16 },
    Ritardando { count: u8, tension_permille: i16 },
    Dotted { count: u8 },
    GridTicks { step_ticks: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VelocityRampMode {
    Flat,
    LinearDecay { end_ratio_permille: u16 },
    LinearCrescendo { start_ratio_permille: u16 },
    ExponentialDecay { decay_permille: u16 },
    AlternatingAccent { accent_delta: i8, accent_every: u8 },
    VShape { trough_ratio_permille: u16 },
    BellCurve { peak_ratio_permille: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GateMode {
    FixedRatio {
        ratio_permille: u16,
    },
    Ramp {
        start_ratio_permille: u16,
        end_ratio_permille: u16,
    },
    Alternating {
        even_ratio_permille: u16,
        odd_ratio_permille: u16,
    },
    LegatoTail {
        ratio_permille: u16,
        last_full_tail: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RatchetPreset {
    SnareRoll16th,
    HiHatTrapTriplet,
    AccelerandoBuild,
    DecayingEcho,
    GhostNoteShuffle,
    StaccatoBurst,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RatchetConfig {
    pub subdivision: RatchetSubdivisionKind,
    pub velocity_ramp: VelocityRampMode,
    pub gate_mode: GateMode,
    pub velocity_floor: u8,
    pub velocity_ceiling: u8,
    pub min_hit_duration_ticks: u64,
    pub humanize_seed: u64,
    pub humanize_timing_ticks: u16,
    pub humanize_velocity_delta: u8,
    pub preserve_first_attack: bool,
    pub legacy_source_ppq: Option<u32>,
}

impl Default for RatchetConfig {
    fn default() -> Self {
        Self {
            subdivision: RatchetSubdivisionKind::Uniform { count: 4 },
            velocity_ramp: VelocityRampMode::Flat,
            gate_mode: GateMode::FixedRatio {
                ratio_permille: 850,
            },
            velocity_floor: MIN_MIDI_VELOCITY,
            velocity_ceiling: MAX_MIDI_VELOCITY,
            min_hit_duration_ticks: 1,
            humanize_seed: 0,
            humanize_timing_ticks: 0,
            humanize_velocity_delta: 0,
            preserve_first_attack: true,
            legacy_source_ppq: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceMidiNote {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpandedRatchetNote {
    pub parent_note_id: u64,
    pub hit_index: u8,
    pub hit_count: u8,
    pub channel: u8,
    pub pitch: u8,
    pub start_tick: u64,
    pub slot_duration_ticks: u64,
    pub gate_duration_ticks: u64,
    pub velocity: u8,
    pub is_accented: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RatchetPlanReport {
    pub events: Vec<ExpandedRatchetNote>,
    pub total_hits: usize,
    pub total_span_ticks: u64,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub average_gate_permille: u16,
    pub remainder_ticks_distributed: u64,
    pub duration_by_hit: BTreeMap<u8, u64>,
    pub accent_indices: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RatchetError {
    InvalidSubdivisionCount {
        actual: u8,
        min: u8,
        max: u8,
    },
    InvalidTripletBeats {
        actual: u8,
    },
    InvalidTension {
        actual: i16,
        min: i16,
        max: i16,
    },
    InvalidGridStep {
        actual: u64,
        min: u64,
        max: u64,
    },
    InvalidGateRatio {
        actual: u16,
        min: u16,
        max: u16,
    },
    InvalidVelocityRatio {
        actual: u16,
        max: u16,
    },
    InvalidAccentInterval {
        actual: u8,
    },
    InvalidVelocityBounds {
        floor: u8,
        ceiling: u8,
    },
    InvalidNoteChannel {
        channel: u8,
    },
    InvalidNotePitch {
        pitch: u8,
    },
    InvalidNoteVelocity {
        velocity: u8,
    },
    ZeroNoteDuration {
        note_id: u64,
    },
    NoteTooShortForSubdivision {
        duration_ticks: u64,
        required_min_ticks: u64,
        hit_count: u8,
    },
    UnsupportedLegacyPpq {
        actual: u32,
    },
    LegacyTickOverflow {
        raw_tick: u64,
        source_ppq: u32,
    },
    InvalidHumanizeTiming {
        actual: u16,
        max: u16,
    },
    InvalidHumanizeVelocity {
        actual: u8,
        max: u8,
    },
    BindingNotFound {
        note_id: u64,
    },
}

impl fmt::Display for RatchetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSubdivisionCount { actual, min, max } => {
                write!(f, "连击细分次数 {actual} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidTripletBeats { actual } => {
                write!(f, "三连音拍组数量 {actual} 无效，必须在 [1, 21] 内")
            }
            Self::InvalidTension { actual, min, max } => {
                write!(f, "速度渐变张力 {actual}‰ 超出允许范围 [{min}‰, {max}‰]")
            }
            Self::InvalidGridStep { actual, min, max } => {
                write!(
                    f,
                    "网格步长 {actual} ticks 超出允许范围 [{min}, {max}] ticks"
                )
            }
            Self::InvalidGateRatio { actual, min, max } => {
                write!(f, "门长占比 {actual}‰ 超出允许范围 [{min}‰, {max}‰]")
            }
            Self::InvalidVelocityRatio { actual, max } => {
                write!(f, "力度斜坡比例 {actual}‰ 超出允许上限 {max}‰")
            }
            Self::InvalidAccentInterval { actual } => {
                write!(f, "重音间隔步数 {actual} 无效，必须大于 0")
            }
            Self::InvalidVelocityBounds { floor, ceiling } => {
                write!(
                    f,
                    "力度上下限 [{floor}, {ceiling}] 无效，必须满足 1 <= 下限 <= 上限 <= 127"
                )
            }
            Self::InvalidNoteChannel { channel } => {
                write!(f, "MIDI 通道 {channel} 无效，必须在 [0, 15] 内")
            }
            Self::InvalidNotePitch { pitch } => {
                write!(f, "MIDI 音高 {pitch} 无效，必须在 [0, 127] 内")
            }
            Self::InvalidNoteVelocity { velocity } => {
                write!(f, "MIDI 力度 {velocity} 无效，必须在 [1, 127] 内")
            }
            Self::ZeroNoteDuration { note_id } => {
                write!(f, "音符 {note_id} 时值为 0，无法执行连击滚奏细分")
            }
            Self::NoteTooShortForSubdivision {
                duration_ticks,
                required_min_ticks,
                hit_count,
            } => {
                write!(
                    f,
                    "音符时值 {duration_ticks} ticks 过短，无法容纳 {hit_count} 次细分（至少需要 {required_min_ticks} ticks）"
                )
            }
            Self::UnsupportedLegacyPpq { actual } => {
                write!(f, "不支持的历史 PPQ 基准 {actual}，必须在 [1, 9600] 内")
            }
            Self::LegacyTickOverflow {
                raw_tick,
                source_ppq,
            } => {
                write!(
                    f,
                    "历史 tick {raw_tick}（PPQ={source_ppq}）换算至 960 PPQ 时发生溢出"
                )
            }
            Self::InvalidHumanizeTiming { actual, max } => {
                write!(f, "人性化时序抖动 {actual} ticks 超出上限 {max} ticks")
            }
            Self::InvalidHumanizeVelocity { actual, max } => {
                write!(f, "人性化力度抖动 {actual} 超出上限 {max}")
            }
            Self::BindingNotFound { note_id } => {
                write!(f, "未找到音符 {note_id} 的连击滚奏绑定配置")
            }
        }
    }
}

impl std::error::Error for RatchetError {}

#[derive(Debug, Clone, Default)]
pub struct RatchetSession {
    bindings: BTreeMap<u64, RatchetConfig>,
}

impl RatchetSession {
    pub fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
        }
    }

    pub fn bind_note(&mut self, note_id: u64, config: RatchetConfig) -> Result<(), RatchetError> {
        validate_config(&config)?;
        self.bindings.insert(note_id, config);
        Ok(())
    }

    pub fn unbind_note(&mut self, note_id: u64) -> Option<RatchetConfig> {
        self.bindings.remove(&note_id)
    }

    pub fn get_binding(&self, note_id: u64) -> Option<&RatchetConfig> {
        self.bindings.get(&note_id)
    }

    pub fn binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn expand_bound_note(
        &self,
        note: &SourceMidiNote,
    ) -> Result<RatchetPlanReport, RatchetError> {
        let config = self
            .bindings
            .get(&note.note_id)
            .ok_or(RatchetError::BindingNotFound {
                note_id: note.note_id,
            })?;
        expand_note_ratchet(note, config)
    }

    pub fn batch_expand_notes(
        &self,
        notes: &[SourceMidiNote],
    ) -> Result<BTreeMap<u64, RatchetPlanReport>, RatchetError> {
        let mut results = BTreeMap::new();
        for note in notes {
            if let Some(config) = self.bindings.get(&note.note_id) {
                let report = expand_note_ratchet(note, config)?;
                results.insert(note.note_id, report);
            }
        }
        Ok(results)
    }
}

pub fn canonical_ppq() -> u64 {
    CANONICAL_PPQ
}

pub fn preset_config(preset: RatchetPreset) -> RatchetConfig {
    match preset {
        RatchetPreset::SnareRoll16th => RatchetConfig {
            subdivision: RatchetSubdivisionKind::GridTicks {
                step_ticks: CANONICAL_PPQ / 4,
            },
            velocity_ramp: VelocityRampMode::LinearCrescendo {
                start_ratio_permille: 450,
            },
            gate_mode: GateMode::FixedRatio {
                ratio_permille: 750,
            },
            velocity_floor: 24,
            velocity_ceiling: MAX_MIDI_VELOCITY,
            min_hit_duration_ticks: 15,
            humanize_seed: 0,
            humanize_timing_ticks: 0,
            humanize_velocity_delta: 0,
            preserve_first_attack: false,
            legacy_source_ppq: None,
        },
        RatchetPreset::HiHatTrapTriplet => RatchetConfig {
            subdivision: RatchetSubdivisionKind::Triplet { beats_count: 1 },
            velocity_ramp: VelocityRampMode::AlternatingAccent {
                accent_delta: 16,
                accent_every: 3,
            },
            gate_mode: GateMode::FixedRatio {
                ratio_permille: 600,
            },
            velocity_floor: 30,
            velocity_ceiling: MAX_MIDI_VELOCITY,
            min_hit_duration_ticks: 10,
            humanize_seed: 0,
            humanize_timing_ticks: 0,
            humanize_velocity_delta: 0,
            preserve_first_attack: true,
            legacy_source_ppq: None,
        },
        RatchetPreset::AccelerandoBuild => RatchetConfig {
            subdivision: RatchetSubdivisionKind::Accelerando {
                count: 8,
                tension_permille: 750,
            },
            velocity_ramp: VelocityRampMode::LinearCrescendo {
                start_ratio_permille: 350,
            },
            gate_mode: GateMode::Ramp {
                start_ratio_permille: 900,
                end_ratio_permille: 450,
            },
            velocity_floor: 20,
            velocity_ceiling: MAX_MIDI_VELOCITY,
            min_hit_duration_ticks: 8,
            humanize_seed: 0,
            humanize_timing_ticks: 0,
            humanize_velocity_delta: 0,
            preserve_first_attack: false,
            legacy_source_ppq: None,
        },
        RatchetPreset::DecayingEcho => RatchetConfig {
            subdivision: RatchetSubdivisionKind::Uniform { count: 6 },
            velocity_ramp: VelocityRampMode::ExponentialDecay {
                decay_permille: 720,
            },
            gate_mode: GateMode::LegatoTail {
                ratio_permille: 800,
                last_full_tail: true,
            },
            velocity_floor: 12,
            velocity_ceiling: MAX_MIDI_VELOCITY,
            min_hit_duration_ticks: 8,
            humanize_seed: 0,
            humanize_timing_ticks: 0,
            humanize_velocity_delta: 0,
            preserve_first_attack: true,
            legacy_source_ppq: None,
        },
        RatchetPreset::GhostNoteShuffle => RatchetConfig {
            subdivision: RatchetSubdivisionKind::Dotted { count: 4 },
            velocity_ramp: VelocityRampMode::AlternatingAccent {
                accent_delta: -28,
                accent_every: 2,
            },
            gate_mode: GateMode::Alternating {
                even_ratio_permille: 850,
                odd_ratio_permille: 500,
            },
            velocity_floor: 18,
            velocity_ceiling: MAX_MIDI_VELOCITY,
            min_hit_duration_ticks: 10,
            humanize_seed: 0,
            humanize_timing_ticks: 0,
            humanize_velocity_delta: 0,
            preserve_first_attack: true,
            legacy_source_ppq: None,
        },
        RatchetPreset::StaccatoBurst => RatchetConfig {
            subdivision: RatchetSubdivisionKind::Uniform { count: 4 },
            velocity_ramp: VelocityRampMode::BellCurve {
                peak_ratio_permille: 1250,
            },
            gate_mode: GateMode::FixedRatio {
                ratio_permille: 300,
            },
            velocity_floor: 20,
            velocity_ceiling: MAX_MIDI_VELOCITY,
            min_hit_duration_ticks: 4,
            humanize_seed: 0,
            humanize_timing_ticks: 0,
            humanize_velocity_delta: 0,
            preserve_first_attack: false,
            legacy_source_ppq: None,
        },
    }
}

pub fn normalize_legacy_tick(raw_tick: u64, source_ppq: u32) -> Result<u64, RatchetError> {
    if source_ppq == 0 || source_ppq > MAX_SUPPORTED_PPQ {
        return Err(RatchetError::UnsupportedLegacyPpq { actual: source_ppq });
    }
    let ppq = u128::from(source_ppq);
    let target = u128::from(CANONICAL_PPQ);
    let numerator = u128::from(raw_tick) * target;
    let rounded = if target.is_multiple_of(ppq) {
        u128::from(raw_tick) * (target / ppq)
    } else {
        (numerator + ppq / 2) / ppq
    };
    u64::try_from(rounded).map_err(|_| RatchetError::LegacyTickOverflow {
        raw_tick,
        source_ppq,
    })
}

pub fn validate_note(note: &SourceMidiNote) -> Result<(), RatchetError> {
    if note.channel > MAX_MIDI_CHANNEL {
        return Err(RatchetError::InvalidNoteChannel {
            channel: note.channel,
        });
    }
    if note.pitch > MAX_MIDI_PITCH {
        return Err(RatchetError::InvalidNotePitch { pitch: note.pitch });
    }
    if note.velocity < MIN_MIDI_VELOCITY || note.velocity > MAX_MIDI_VELOCITY {
        return Err(RatchetError::InvalidNoteVelocity {
            velocity: note.velocity,
        });
    }
    if note.duration_ticks == 0 {
        return Err(RatchetError::ZeroNoteDuration {
            note_id: note.note_id,
        });
    }
    Ok(())
}

pub fn validate_config(config: &RatchetConfig) -> Result<(), RatchetError> {
    match config.subdivision {
        RatchetSubdivisionKind::Uniform { count } | RatchetSubdivisionKind::Dotted { count } => {
            if !(MIN_SUBDIVISION_COUNT..=MAX_SUBDIVISION_COUNT).contains(&count) {
                return Err(RatchetError::InvalidSubdivisionCount {
                    actual: count,
                    min: MIN_SUBDIVISION_COUNT,
                    max: MAX_SUBDIVISION_COUNT,
                });
            }
        }
        RatchetSubdivisionKind::Triplet { beats_count } => {
            if beats_count == 0 || beats_count > (MAX_SUBDIVISION_COUNT / 3) {
                return Err(RatchetError::InvalidTripletBeats {
                    actual: beats_count,
                });
            }
        }
        RatchetSubdivisionKind::Accelerando {
            count,
            tension_permille,
        }
        | RatchetSubdivisionKind::Ritardando {
            count,
            tension_permille,
        } => {
            if !(MIN_SUBDIVISION_COUNT..=MAX_SUBDIVISION_COUNT).contains(&count) {
                return Err(RatchetError::InvalidSubdivisionCount {
                    actual: count,
                    min: MIN_SUBDIVISION_COUNT,
                    max: MAX_SUBDIVISION_COUNT,
                });
            }
            if !(MIN_TENSION_PERMILLE..=MAX_TENSION_PERMILLE).contains(&tension_permille) {
                return Err(RatchetError::InvalidTension {
                    actual: tension_permille,
                    min: MIN_TENSION_PERMILLE,
                    max: MAX_TENSION_PERMILLE,
                });
            }
        }
        RatchetSubdivisionKind::GridTicks { step_ticks } => {
            if !(MIN_GRID_STEP_TICKS..=MAX_GRID_STEP_TICKS).contains(&step_ticks) {
                return Err(RatchetError::InvalidGridStep {
                    actual: step_ticks,
                    min: MIN_GRID_STEP_TICKS,
                    max: MAX_GRID_STEP_TICKS,
                });
            }
        }
    }

    match config.velocity_ramp {
        VelocityRampMode::Flat => {}
        VelocityRampMode::LinearDecay { end_ratio_permille } => {
            if end_ratio_permille > 2000 {
                return Err(RatchetError::InvalidVelocityRatio {
                    actual: end_ratio_permille,
                    max: 2000,
                });
            }
        }
        VelocityRampMode::LinearCrescendo {
            start_ratio_permille,
        } => {
            if start_ratio_permille > 2000 {
                return Err(RatchetError::InvalidVelocityRatio {
                    actual: start_ratio_permille,
                    max: 2000,
                });
            }
        }
        VelocityRampMode::ExponentialDecay { decay_permille } => {
            if decay_permille > 1500 {
                return Err(RatchetError::InvalidVelocityRatio {
                    actual: decay_permille,
                    max: 1500,
                });
            }
        }
        VelocityRampMode::AlternatingAccent { accent_every, .. } => {
            if accent_every == 0 {
                return Err(RatchetError::InvalidAccentInterval {
                    actual: accent_every,
                });
            }
        }
        VelocityRampMode::VShape {
            trough_ratio_permille,
        } => {
            if trough_ratio_permille > 2000 {
                return Err(RatchetError::InvalidVelocityRatio {
                    actual: trough_ratio_permille,
                    max: 2000,
                });
            }
        }
        VelocityRampMode::BellCurve {
            peak_ratio_permille,
        } => {
            if peak_ratio_permille > 2000 {
                return Err(RatchetError::InvalidVelocityRatio {
                    actual: peak_ratio_permille,
                    max: 2000,
                });
            }
        }
    }

    match config.gate_mode {
        GateMode::FixedRatio { ratio_permille } | GateMode::LegatoTail { ratio_permille, .. } => {
            validate_gate_ratio(ratio_permille)?;
        }
        GateMode::Ramp {
            start_ratio_permille,
            end_ratio_permille,
        } => {
            validate_gate_ratio(start_ratio_permille)?;
            validate_gate_ratio(end_ratio_permille)?;
        }
        GateMode::Alternating {
            even_ratio_permille,
            odd_ratio_permille,
        } => {
            validate_gate_ratio(even_ratio_permille)?;
            validate_gate_ratio(odd_ratio_permille)?;
        }
    }

    if config.velocity_floor < MIN_MIDI_VELOCITY
        || config.velocity_ceiling > MAX_MIDI_VELOCITY
        || config.velocity_floor > config.velocity_ceiling
    {
        return Err(RatchetError::InvalidVelocityBounds {
            floor: config.velocity_floor,
            ceiling: config.velocity_ceiling,
        });
    }

    if config.humanize_timing_ticks > MAX_HUMANIZE_TIMING_TICKS {
        return Err(RatchetError::InvalidHumanizeTiming {
            actual: config.humanize_timing_ticks,
            max: MAX_HUMANIZE_TIMING_TICKS,
        });
    }

    if config.humanize_velocity_delta > MAX_HUMANIZE_VELOCITY_DELTA {
        return Err(RatchetError::InvalidHumanizeVelocity {
            actual: config.humanize_velocity_delta,
            max: MAX_HUMANIZE_VELOCITY_DELTA,
        });
    }

    if let Some(ppq) = config.legacy_source_ppq {
        if ppq == 0 || ppq > MAX_SUPPORTED_PPQ {
            return Err(RatchetError::UnsupportedLegacyPpq { actual: ppq });
        }
    }

    Ok(())
}

fn validate_gate_ratio(ratio_permille: u16) -> Result<(), RatchetError> {
    if !(MIN_GATE_RATIO_PERMILLE..=MAX_GATE_RATIO_PERMILLE).contains(&ratio_permille) {
        return Err(RatchetError::InvalidGateRatio {
            actual: ratio_permille,
            min: MIN_GATE_RATIO_PERMILLE,
            max: MAX_GATE_RATIO_PERMILLE,
        });
    }
    Ok(())
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn signed_jitter(seed: u64, note_id: u64, hit_index: u8, tag: u64, magnitude: u64) -> i64 {
    if magnitude == 0 || seed == 0 {
        return 0;
    }
    let mixed = seed
        ^ note_id.wrapping_mul(0xD6E8_FEB8_6659_FD93)
        ^ (u64::from(hit_index)).wrapping_mul(0xA076_1D64_78BD_642F)
        ^ tag;
    let hashed = splitmix64(mixed);
    let span = magnitude.saturating_mul(2).saturating_add(1);
    let offset = hashed % span;
    (offset as i64) - (magnitude as i64)
}

fn compute_slot_durations(
    total_duration: u64,
    subdivision: RatchetSubdivisionKind,
) -> (Vec<u64>, u64) {
    match subdivision {
        RatchetSubdivisionKind::Uniform { count } => {
            distribute_equal(total_duration, usize::from(count))
        }
        RatchetSubdivisionKind::Triplet { beats_count } => {
            distribute_equal(total_duration, usize::from(beats_count) * 3)
        }
        RatchetSubdivisionKind::Dotted { count } => {
            let n = usize::from(count);
            let mut weights = Vec::with_capacity(n);
            for i in 0..n {
                weights.push(if i % 2 == 0 { 3000_u64 } else { 1000_u64 });
            }
            distribute_by_weights(total_duration, &weights)
        }
        RatchetSubdivisionKind::Accelerando {
            count,
            tension_permille,
        } => {
            let weights = build_tempo_curve_weights(usize::from(count), tension_permille, true);
            distribute_by_weights(total_duration, &weights)
        }
        RatchetSubdivisionKind::Ritardando {
            count,
            tension_permille,
        } => {
            let weights = build_tempo_curve_weights(usize::from(count), tension_permille, false);
            distribute_by_weights(total_duration, &weights)
        }
        RatchetSubdivisionKind::GridTicks { step_ticks } => {
            let mut slots = Vec::new();
            let mut remaining = total_duration;
            let cap = usize::from(MAX_SUBDIVISION_COUNT);
            while remaining > 0 && slots.len() < cap {
                if remaining >= step_ticks && slots.len() + 1 < cap {
                    slots.push(step_ticks);
                    remaining -= step_ticks;
                } else {
                    slots.push(remaining);
                    remaining = 0;
                }
            }
            (slots, 0)
        }
    }
}

fn distribute_equal(total: u64, count: usize) -> (Vec<u64>, u64) {
    if count == 0 {
        return (Vec::new(), 0);
    }
    let n = count as u64;
    let base = total / n;
    let rem = total % n;
    let mut slots = Vec::with_capacity(count);
    for i in 0..count {
        let extra = u64::from((i as u64) < rem);
        slots.push(base + extra);
    }
    (slots, rem)
}

fn build_tempo_curve_weights(count: usize, tension_permille: i16, accel: bool) -> Vec<u64> {
    if count <= 1 {
        return vec![1000; count];
    }
    let ratio =
        u64::from(tension_permille.clamp(MIN_TENSION_PERMILLE, MAX_TENSION_PERMILLE) as u16);
    let mut weights = Vec::with_capacity(count);
    let mut current = 10000_u64;
    for _ in 0..count {
        weights.push(current.max(1));
        current = ((u128::from(current) * u128::from(ratio)) / 1000_u128) as u64;
    }
    if !accel {
        weights.reverse();
    }
    weights
}

fn distribute_by_weights(total: u64, weights: &[u64]) -> (Vec<u64>, u64) {
    if weights.is_empty() {
        return (Vec::new(), 0);
    }
    let weight_sum: u128 = weights.iter().map(|w| u128::from(*w)).sum();
    if weight_sum == 0 {
        return distribute_equal(total, weights.len());
    }
    let mut slots = Vec::with_capacity(weights.len());
    let mut allocated: u64 = 0;
    for (idx, w) in weights.iter().enumerate() {
        if idx + 1 == weights.len() {
            slots.push(total.saturating_sub(allocated));
        } else {
            let portion = ((u128::from(total) * u128::from(*w)) / weight_sum) as u64;
            let clamped = portion.max(1).min(total.saturating_sub(allocated));
            slots.push(clamped);
            allocated = allocated.saturating_add(clamped);
        }
    }
    let rem = total.saturating_sub(weights.len() as u64 * (total / weights.len() as u64));
    (slots, rem)
}

fn compute_hit_velocity(
    base_velocity: u8,
    hit_index: usize,
    hit_count: usize,
    mode: VelocityRampMode,
    preserve_first_attack: bool,
    floor: u8,
    ceiling: u8,
) -> (u8, bool) {
    if preserve_first_attack && hit_index == 0 {
        return (base_velocity.clamp(floor, ceiling), true);
    }

    let base = i32::from(base_velocity);
    let last_idx = hit_count.saturating_sub(1).max(1) as i32;
    let idx = hit_index as i32;
    let mut accented = false;

    let raw_vel = match mode {
        VelocityRampMode::Flat => base,
        VelocityRampMode::LinearDecay { end_ratio_permille } => {
            let end_r = i32::from(end_ratio_permille);
            let ratio = 1000 + ((end_r - 1000) * idx) / last_idx;
            (base * ratio + 500) / 1000
        }
        VelocityRampMode::LinearCrescendo {
            start_ratio_permille,
        } => {
            let start_r = i32::from(start_ratio_permille);
            let ratio = start_r + ((1000 - start_r) * idx) / last_idx;
            (base * ratio + 500) / 1000
        }
        VelocityRampMode::ExponentialDecay { decay_permille } => {
            let mut acc = u128::from(base_velocity) * 1000_u128;
            let d = u128::from(decay_permille);
            for _ in 0..hit_index {
                acc = (acc * d + 500_u128) / 1000_u128;
            }
            ((acc + 500_u128) / 1000_u128) as i32
        }
        VelocityRampMode::AlternatingAccent {
            accent_delta,
            accent_every,
        } => {
            let interval = usize::from(accent_every.max(1));
            if hit_index % interval == 0 {
                accented = accent_delta > 0;
                base + i32::from(accent_delta)
            } else {
                base
            }
        }
        VelocityRampMode::VShape {
            trough_ratio_permille,
        } => {
            let trough_r = i32::from(trough_ratio_permille);
            let dist_from_edge =
                hit_index.min(hit_count.saturating_sub(1).saturating_sub(hit_index));
            let half = (hit_count.saturating_sub(1) / 2).max(1) as i32;
            let ratio = 1000 + ((trough_r - 1000) * (dist_from_edge as i32)) / half;
            (base * ratio + 500) / 1000
        }
        VelocityRampMode::BellCurve {
            peak_ratio_permille,
        } => {
            let peak_r = i32::from(peak_ratio_permille);
            let dist_from_edge =
                hit_index.min(hit_count.saturating_sub(1).saturating_sub(hit_index));
            let half = (hit_count.saturating_sub(1) / 2).max(1) as i32;
            let ratio = 1000 + ((peak_r - 1000) * (dist_from_edge as i32)) / half;
            accented = dist_from_edge as i32 == half && peak_r > 1000;
            (base * ratio + 500) / 1000
        }
    };

    (
        raw_vel.clamp(i32::from(floor), i32::from(ceiling)) as u8,
        accented,
    )
}

fn compute_gate_ratio_permille(hit_index: usize, hit_count: usize, mode: GateMode) -> u16 {
    match mode {
        GateMode::FixedRatio { ratio_permille } => ratio_permille,
        GateMode::Ramp {
            start_ratio_permille,
            end_ratio_permille,
        } => {
            let last_idx = hit_count.saturating_sub(1).max(1) as i32;
            let start = i32::from(start_ratio_permille);
            let end = i32::from(end_ratio_permille);
            let ratio = start + ((end - start) * (hit_index as i32)) / last_idx;
            ratio.clamp(
                i32::from(MIN_GATE_RATIO_PERMILLE),
                i32::from(MAX_GATE_RATIO_PERMILLE),
            ) as u16
        }
        GateMode::Alternating {
            even_ratio_permille,
            odd_ratio_permille,
        } => {
            if hit_index % 2 == 0 {
                even_ratio_permille
            } else {
                odd_ratio_permille
            }
        }
        GateMode::LegatoTail {
            ratio_permille,
            last_full_tail,
        } => {
            if last_full_tail && hit_index + 1 == hit_count {
                MAX_GATE_RATIO_PERMILLE
            } else {
                ratio_permille
            }
        }
    }
}

pub fn expand_note_ratchet(
    note: &SourceMidiNote,
    config: &RatchetConfig,
) -> Result<RatchetPlanReport, RatchetError> {
    validate_note(note)?;
    validate_config(config)?;

    let (start_tick, total_duration) = if let Some(source_ppq) = config.legacy_source_ppq {
        (
            normalize_legacy_tick(note.start_tick, source_ppq)?,
            normalize_legacy_tick(note.duration_ticks, source_ppq)?,
        )
    } else {
        (note.start_tick, note.duration_ticks)
    };

    let (slot_durations, remainder_ticks_distributed) =
        compute_slot_durations(total_duration, config.subdivision);

    let hit_count = slot_durations.len();
    let required_min_ticks =
        (hit_count as u64).saturating_mul(config.min_hit_duration_ticks.max(1));
    if total_duration < required_min_ticks {
        return Err(RatchetError::NoteTooShortForSubdivision {
            duration_ticks: total_duration,
            required_min_ticks,
            hit_count: hit_count as u8,
        });
    }

    let note_end_tick = start_tick.saturating_add(total_duration);
    let mut events = Vec::with_capacity(hit_count);
    let mut cursor = start_tick;
    let mut min_velocity = MAX_MIDI_VELOCITY;
    let mut max_velocity = MIN_MIDI_VELOCITY;
    let mut gate_ratio_sum: u64 = 0;
    let mut duration_by_hit = BTreeMap::new();
    let mut accent_indices = BTreeSet::new();

    for (idx, slot_dur) in slot_durations.iter().enumerate() {
        let hit_index = idx as u8;
        let timing_jitter = if idx == 0 {
            0
        } else {
            signed_jitter(
                config.humanize_seed,
                note.note_id,
                hit_index,
                0x5449_4D45,
                u64::from(config.humanize_timing_ticks),
            )
        };
        let shifted_start = if timing_jitter >= 0 {
            cursor.saturating_add(timing_jitter as u64)
        } else {
            cursor.saturating_sub(timing_jitter.unsigned_abs())
        };
        let hit_start = shifted_start
            .max(start_tick)
            .min(note_end_tick.saturating_sub(1));

        let gate_permille = compute_gate_ratio_permille(idx, hit_count, config.gate_mode);
        gate_ratio_sum = gate_ratio_sum.saturating_add(u64::from(gate_permille));

        let raw_gate =
            ((u128::from(*slot_dur) * u128::from(gate_permille) + 500_u128) / 1000_u128) as u64;
        let max_gate_in_note = note_end_tick.saturating_sub(hit_start).max(1);
        let gate_duration_ticks = raw_gate.max(1).min(max_gate_in_note);

        let (base_hit_vel, is_accented) = compute_hit_velocity(
            note.velocity,
            idx,
            hit_count,
            config.velocity_ramp,
            config.preserve_first_attack,
            config.velocity_floor,
            config.velocity_ceiling,
        );
        let vel_jitter = signed_jitter(
            config.humanize_seed,
            note.note_id,
            hit_index,
            0x5645_4C4F,
            u64::from(config.humanize_velocity_delta),
        );
        let final_vel = (i32::from(base_hit_vel) + vel_jitter as i32).clamp(
            i32::from(config.velocity_floor),
            i32::from(config.velocity_ceiling),
        ) as u8;

        if final_vel < min_velocity {
            min_velocity = final_vel;
        }
        if final_vel > max_velocity {
            max_velocity = final_vel;
        }
        if is_accented {
            accent_indices.insert(hit_index);
        }
        duration_by_hit.insert(hit_index, *slot_dur);

        events.push(ExpandedRatchetNote {
            parent_note_id: note.note_id,
            hit_index,
            hit_count: hit_count as u8,
            channel: note.channel,
            pitch: note.pitch,
            start_tick: hit_start,
            slot_duration_ticks: *slot_dur,
            gate_duration_ticks,
            velocity: final_vel,
            is_accented,
        });

        cursor = cursor.saturating_add(*slot_dur);
    }

    let average_gate_permille = if hit_count == 0 {
        0
    } else {
        ((gate_ratio_sum + (hit_count as u64) / 2) / (hit_count as u64)) as u16
    };

    Ok(RatchetPlanReport {
        events,
        total_hits: hit_count,
        total_span_ticks: total_duration,
        min_velocity,
        max_velocity,
        average_gate_permille,
        remainder_ticks_distributed,
        duration_by_hit,
        accent_indices,
    })
}

#[cfg(test)]
mod tests;
