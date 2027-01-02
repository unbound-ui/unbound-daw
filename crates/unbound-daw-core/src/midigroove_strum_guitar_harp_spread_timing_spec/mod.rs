use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const REFERENCE_PPQ: u64 = 960;
const DEFAULT_CLUSTER_TOLERANCE_TICKS: u64 = 30;
const MAX_CLUSTER_TOLERANCE_TICKS: u64 = 480;
const DEFAULT_MIN_CLUSTER_SIZE: usize = 2;
const MAX_SPREAD_TICKS: u64 = 3_840;
const MAX_MIDI_PITCH: u8 = 127;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const DEFAULT_MIN_DURATION_TICKS: u64 = 15;
const MAX_VELOCITY_SCALE: f64 = 4.0;

pub fn reference_ppq() -> u64 {
    REFERENCE_PPQ
}

pub fn default_cluster_tolerance_ticks() -> u64 {
    DEFAULT_CLUSTER_TOLERANCE_TICKS
}

pub fn default_min_duration_ticks() -> u64 {
    DEFAULT_MIN_DURATION_TICKS
}

#[derive(Debug, Clone, PartialEq)]
pub enum StrumSpecError {
    InvalidPitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidVelocity {
        note_id: u64,
        velocity: u8,
    },
    InvalidChannel {
        note_id: u64,
        channel: u8,
    },
    ZeroDurationInput {
        note_id: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    ClusterToleranceOutOfRange {
        tolerance_ticks: u64,
        max_ticks: u64,
    },
    InvalidMinClusterSize {
        min_size: usize,
    },
    SpreadOutOfRange {
        spread_ticks: u64,
        max_ticks: u64,
    },
    InvalidTension {
        tension: f64,
    },
    InvalidNormalizedPosition {
        pos: f64,
    },
    EmptyDirectionPattern,
    InvalidBeatAlternate {
        beats_per_bar: u8,
        subdivision_ticks: u64,
    },
    InvalidVelocityBounds {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidVelocityScale {
        scale: f64,
    },
    ZeroMinProtectedDuration,
}

impl fmt::Display for StrumSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPitch { note_id, pitch } => {
                write!(
                    f,
                    "音符 {} 的音高 {} 超出 MIDI 合法范围 0..={}",
                    note_id, pitch, MAX_MIDI_PITCH
                )
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {} 的力度 {} 超出 MIDI 合法范围 {}..={}",
                    note_id, velocity, MIN_MIDI_VELOCITY, MAX_MIDI_VELOCITY
                )
            }
            Self::InvalidChannel { note_id, channel } => {
                write!(
                    f,
                    "音符 {} 的通道 {} 超出 MIDI 合法范围 0..={}",
                    note_id, channel, MAX_MIDI_CHANNEL
                )
            }
            Self::ZeroDurationInput { note_id } => {
                write!(f, "音符 {} 的原始时值必须大于 0 tick", note_id)
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "输入音符序列中存在重复的音符标识 {}", note_id)
            }
            Self::ClusterToleranceOutOfRange {
                tolerance_ticks,
                max_ticks,
            } => {
                write!(
                    f,
                    "和弦聚类容差 {} ticks 超出上限 {} ticks",
                    tolerance_ticks, max_ticks
                )
            }
            Self::InvalidMinClusterSize { min_size } => {
                write!(f, "和弦最小音符数 {} 无效，至少需要 2 个音符", min_size)
            }
            Self::SpreadOutOfRange {
                spread_ticks,
                max_ticks,
            } => {
                write!(
                    f,
                    "扫弦展开时值 {} ticks 超出允许上限 {} ticks",
                    spread_ticks, max_ticks
                )
            }
            Self::InvalidTension { tension } => {
                write!(
                    f,
                    "扫弦张力参数 {} 无效，必须为 -1.0..=1.0 内的有限数值",
                    tension
                )
            }
            Self::InvalidNormalizedPosition { pos } => {
                write!(
                    f,
                    "归一化弦序位置 {} 无效，必须为 0.0..=1.0 内的有限数值",
                    pos
                )
            }
            Self::EmptyDirectionPattern => {
                write!(f, "自定义扫弦方向序列不能为空")
            }
            Self::InvalidBeatAlternate {
                beats_per_bar,
                subdivision_ticks,
            } => {
                write!(
                    f,
                    "按拍交替扫弦参数无效：每小节拍数 {} 与细分时值 {} 必须均大于 0",
                    beats_per_bar, subdivision_ticks
                )
            }
            Self::InvalidVelocityBounds {
                min_velocity,
                max_velocity,
            } => {
                write!(
                    f,
                    "力度范围上下界无效：下界 {}，上界 {}（需满足 1 <= 下界 <= 上界 <= 127）",
                    min_velocity, max_velocity
                )
            }
            Self::InvalidVelocityScale { scale } => {
                write!(
                    f,
                    "力度缩放系数 {} 无效，必须为 0.0..={} 内的有限数值",
                    scale, MAX_VELOCITY_SCALE
                )
            }
            Self::ZeroMinProtectedDuration => {
                write!(f, "防截断最小保护时值必须大于 0 tick")
            }
        }
    }
}

impl std::error::Error for StrumSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrumNoteInput {
    pub note_id: u64,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub channel: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrokePolarity {
    Down,
    Up,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StrumDirection {
    Down,
    Up,
    AlternateDownFirst,
    AlternateUpFirst,
    BeatAlternate {
        beats_per_bar: u8,
        subdivision_ticks: u64,
    },
    Pattern(Vec<StrokePolarity>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpreadCurveMode {
    Linear,
    TensionPower,
    SCurve,
    HarpGlissando,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumAnchorMode {
    FirstNoteOnBeat,
    LastNoteOnBeat,
    CenteredOnBeat,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumSpreadSpec {
    pub total_spread_ticks: u64,
    pub per_string_ticks: Option<u64>,
    pub curve_mode: SpreadCurveMode,
    pub tension: f64,
    pub anchor_mode: StrumAnchorMode,
    pub clamp_negative_to_zero: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VelocityRampMode {
    Flat,
    LinearSlope {
        start_scale: f64,
        end_scale: f64,
    },
    ExponentialCurve {
        start_scale: f64,
        end_scale: f64,
        tension: f64,
    },
    AccentEnds {
        first_boost: i16,
        last_boost: i16,
        inner_scale: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityRampSpec {
    pub mode: VelocityRampMode,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationProtectPolicy {
    PreserveEndTick {
        min_duration_ticks: u64,
    },
    PreserveDuration,
    ClampToNextCluster {
        min_duration_ticks: u64,
        gap_ticks: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClusterDetectionSpec {
    pub tolerance_ticks: u64,
    pub min_cluster_size: usize,
    pub group_by_channel: bool,
}

impl Default for ClusterDetectionSpec {
    fn default() -> Self {
        Self {
            tolerance_ticks: DEFAULT_CLUSTER_TOLERANCE_TICKS,
            min_cluster_size: DEFAULT_MIN_CLUSTER_SIZE,
            group_by_channel: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumPresetKind {
    AcousticGuitarDown,
    AcousticGuitarAlternate,
    ElectricArpTight,
    ConcertHarpGlissando,
    PreBeatLeadIn,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumEngineConfig {
    pub clustering: ClusterDetectionSpec,
    pub direction: StrumDirection,
    pub spread: StrumSpreadSpec,
    pub velocity_ramp: VelocityRampSpec,
    pub duration_protect: DurationProtectPolicy,
}

impl StrumEngineConfig {
    pub fn from_preset(kind: StrumPresetKind) -> Self {
        match kind {
            StrumPresetKind::AcousticGuitarDown => Self {
                clustering: ClusterDetectionSpec::default(),
                direction: StrumDirection::Down,
                spread: StrumSpreadSpec {
                    total_spread_ticks: 90,
                    per_string_ticks: None,
                    curve_mode: SpreadCurveMode::TensionPower,
                    tension: 0.25,
                    anchor_mode: StrumAnchorMode::FirstNoteOnBeat,
                    clamp_negative_to_zero: true,
                },
                velocity_ramp: VelocityRampSpec {
                    mode: VelocityRampMode::LinearSlope {
                        start_scale: 1.04,
                        end_scale: 0.80,
                    },
                    min_velocity: 20,
                    max_velocity: 127,
                },
                duration_protect: DurationProtectPolicy::PreserveEndTick {
                    min_duration_ticks: DEFAULT_MIN_DURATION_TICKS,
                },
            },
            StrumPresetKind::AcousticGuitarAlternate => Self {
                clustering: ClusterDetectionSpec::default(),
                direction: StrumDirection::AlternateDownFirst,
                spread: StrumSpreadSpec {
                    total_spread_ticks: 75,
                    per_string_ticks: None,
                    curve_mode: SpreadCurveMode::TensionPower,
                    tension: 0.15,
                    anchor_mode: StrumAnchorMode::FirstNoteOnBeat,
                    clamp_negative_to_zero: true,
                },
                velocity_ramp: VelocityRampSpec {
                    mode: VelocityRampMode::LinearSlope {
                        start_scale: 1.0,
                        end_scale: 0.84,
                    },
                    min_velocity: 24,
                    max_velocity: 127,
                },
                duration_protect: DurationProtectPolicy::PreserveEndTick {
                    min_duration_ticks: DEFAULT_MIN_DURATION_TICKS,
                },
            },
            StrumPresetKind::ElectricArpTight => Self {
                clustering: ClusterDetectionSpec::default(),
                direction: StrumDirection::BeatAlternate {
                    beats_per_bar: 4,
                    subdivision_ticks: REFERENCE_PPQ / 2,
                },
                spread: StrumSpreadSpec {
                    total_spread_ticks: 48,
                    per_string_ticks: None,
                    curve_mode: SpreadCurveMode::Linear,
                    tension: 0.0,
                    anchor_mode: StrumAnchorMode::FirstNoteOnBeat,
                    clamp_negative_to_zero: true,
                },
                velocity_ramp: VelocityRampSpec {
                    mode: VelocityRampMode::AccentEnds {
                        first_boost: 8,
                        last_boost: 6,
                        inner_scale: 0.90,
                    },
                    min_velocity: 28,
                    max_velocity: 127,
                },
                duration_protect: DurationProtectPolicy::PreserveEndTick {
                    min_duration_ticks: DEFAULT_MIN_DURATION_TICKS,
                },
            },
            StrumPresetKind::ConcertHarpGlissando => Self {
                clustering: ClusterDetectionSpec {
                    tolerance_ticks: 40,
                    min_cluster_size: 2,
                    group_by_channel: true,
                },
                direction: StrumDirection::Down,
                spread: StrumSpreadSpec {
                    total_spread_ticks: 480,
                    per_string_ticks: Some(45),
                    curve_mode: SpreadCurveMode::HarpGlissando,
                    tension: -0.25,
                    anchor_mode: StrumAnchorMode::FirstNoteOnBeat,
                    clamp_negative_to_zero: true,
                },
                velocity_ramp: VelocityRampSpec {
                    mode: VelocityRampMode::ExponentialCurve {
                        start_scale: 0.82,
                        end_scale: 1.08,
                        tension: -0.20,
                    },
                    min_velocity: 16,
                    max_velocity: 124,
                },
                duration_protect: DurationProtectPolicy::PreserveEndTick {
                    min_duration_ticks: 30,
                },
            },
            StrumPresetKind::PreBeatLeadIn => Self {
                clustering: ClusterDetectionSpec::default(),
                direction: StrumDirection::Down,
                spread: StrumSpreadSpec {
                    total_spread_ticks: 120,
                    per_string_ticks: None,
                    curve_mode: SpreadCurveMode::SCurve,
                    tension: 0.30,
                    anchor_mode: StrumAnchorMode::LastNoteOnBeat,
                    clamp_negative_to_zero: true,
                },
                velocity_ramp: VelocityRampSpec {
                    mode: VelocityRampMode::LinearSlope {
                        start_scale: 0.78,
                        end_scale: 1.06,
                    },
                    min_velocity: 20,
                    max_velocity: 127,
                },
                duration_protect: DurationProtectPolicy::PreserveEndTick {
                    min_duration_ticks: DEFAULT_MIN_DURATION_TICKS,
                },
            },
        }
    }

    pub fn validate(&self) -> Result<(), StrumSpecError> {
        validate_clustering(&self.clustering)?;
        validate_direction(&self.direction)?;
        validate_spread(&self.spread)?;
        validate_velocity_ramp(&self.velocity_ramp)?;
        validate_duration_protect(self.duration_protect)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedChordCluster {
    pub cluster_index: usize,
    pub anchor_tick: u64,
    pub source_span_ticks: u64,
    pub channel: Option<u8>,
    pub polarity: StrokePolarity,
    pub effective_spread_ticks: u64,
    pub note_ids_in_stroke_order: Vec<u64>,
    pub min_pitch: u8,
    pub max_pitch: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrummedNote {
    pub note_id: u64,
    pub pitch: u8,
    pub channel: u8,
    pub original_start_tick: u64,
    pub original_duration_ticks: u64,
    pub original_velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub cluster_index: Option<usize>,
    pub string_order_index: Option<usize>,
    pub stroke_polarity: Option<StrokePolarity>,
    pub end_preserve_floored: bool,
    pub zero_tick_clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumDiagnosticKind {
    ZeroTickClamped,
    EndPreserveFloorApplied,
    NextClusterOverlapTrimmed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumDiagnostic {
    pub note_id: u64,
    pub kind: StrumDiagnosticKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumApplyReport {
    pub notes: Vec<StrummedNote>,
    pub clusters: Vec<DetectedChordCluster>,
    pub diagnostics: Vec<StrumDiagnostic>,
    pub untouched_solo_count: usize,
    pub end_preserve_floor_hits: usize,
    pub zero_tick_clamp_hits: usize,
    pub overlap_trim_hits: usize,
}

fn validate_clustering(spec: &ClusterDetectionSpec) -> Result<(), StrumSpecError> {
    if spec.tolerance_ticks > MAX_CLUSTER_TOLERANCE_TICKS {
        return Err(StrumSpecError::ClusterToleranceOutOfRange {
            tolerance_ticks: spec.tolerance_ticks,
            max_ticks: MAX_CLUSTER_TOLERANCE_TICKS,
        });
    }
    if spec.min_cluster_size < 2 {
        return Err(StrumSpecError::InvalidMinClusterSize {
            min_size: spec.min_cluster_size,
        });
    }
    Ok(())
}

fn validate_direction(direction: &StrumDirection) -> Result<(), StrumSpecError> {
    match direction {
        StrumDirection::Down
        | StrumDirection::Up
        | StrumDirection::AlternateDownFirst
        | StrumDirection::AlternateUpFirst => Ok(()),
        StrumDirection::BeatAlternate {
            beats_per_bar,
            subdivision_ticks,
        } => {
            if *beats_per_bar == 0 || *subdivision_ticks == 0 {
                return Err(StrumSpecError::InvalidBeatAlternate {
                    beats_per_bar: *beats_per_bar,
                    subdivision_ticks: *subdivision_ticks,
                });
            }
            Ok(())
        }
        StrumDirection::Pattern(steps) => {
            if steps.is_empty() {
                return Err(StrumSpecError::EmptyDirectionPattern);
            }
            Ok(())
        }
    }
}

fn validate_tension(tension: f64) -> Result<(), StrumSpecError> {
    if !tension.is_finite() || !(-1.0..=1.0).contains(&tension) {
        return Err(StrumSpecError::InvalidTension { tension });
    }
    Ok(())
}

fn validate_scale(scale: f64) -> Result<(), StrumSpecError> {
    if !scale.is_finite() || !(0.0..=MAX_VELOCITY_SCALE).contains(&scale) {
        return Err(StrumSpecError::InvalidVelocityScale { scale });
    }
    Ok(())
}

fn validate_spread(spec: &StrumSpreadSpec) -> Result<(), StrumSpecError> {
    if spec.total_spread_ticks > MAX_SPREAD_TICKS {
        return Err(StrumSpecError::SpreadOutOfRange {
            spread_ticks: spec.total_spread_ticks,
            max_ticks: MAX_SPREAD_TICKS,
        });
    }
    if let Some(step) = spec.per_string_ticks
        && step > MAX_SPREAD_TICKS
    {
        return Err(StrumSpecError::SpreadOutOfRange {
            spread_ticks: step,
            max_ticks: MAX_SPREAD_TICKS,
        });
    }
    validate_tension(spec.tension)?;
    Ok(())
}

fn validate_velocity_ramp(spec: &VelocityRampSpec) -> Result<(), StrumSpecError> {
    if spec.min_velocity < MIN_MIDI_VELOCITY
        || spec.max_velocity > MAX_MIDI_VELOCITY
        || spec.min_velocity > spec.max_velocity
    {
        return Err(StrumSpecError::InvalidVelocityBounds {
            min_velocity: spec.min_velocity,
            max_velocity: spec.max_velocity,
        });
    }
    match &spec.mode {
        VelocityRampMode::Flat => Ok(()),
        VelocityRampMode::LinearSlope {
            start_scale,
            end_scale,
        } => {
            validate_scale(*start_scale)?;
            validate_scale(*end_scale)?;
            Ok(())
        }
        VelocityRampMode::ExponentialCurve {
            start_scale,
            end_scale,
            tension,
        } => {
            validate_scale(*start_scale)?;
            validate_scale(*end_scale)?;
            validate_tension(*tension)?;
            Ok(())
        }
        VelocityRampMode::AccentEnds { inner_scale, .. } => {
            validate_scale(*inner_scale)?;
            Ok(())
        }
    }
}

fn validate_duration_protect(policy: DurationProtectPolicy) -> Result<(), StrumSpecError> {
    match policy {
        DurationProtectPolicy::PreserveDuration => Ok(()),
        DurationProtectPolicy::PreserveEndTick { min_duration_ticks }
        | DurationProtectPolicy::ClampToNextCluster {
            min_duration_ticks, ..
        } => {
            if min_duration_ticks == 0 {
                return Err(StrumSpecError::ZeroMinProtectedDuration);
            }
            Ok(())
        }
    }
}

fn validate_notes(notes: &[StrumNoteInput]) -> Result<(), StrumSpecError> {
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(StrumSpecError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if note.pitch > MAX_MIDI_PITCH {
            return Err(StrumSpecError::InvalidPitch {
                note_id: note.note_id,
                pitch: note.pitch,
            });
        }
        if note.velocity < MIN_MIDI_VELOCITY || note.velocity > MAX_MIDI_VELOCITY {
            return Err(StrumSpecError::InvalidVelocity {
                note_id: note.note_id,
                velocity: note.velocity,
            });
        }
        if note.channel > MAX_MIDI_CHANNEL {
            return Err(StrumSpecError::InvalidChannel {
                note_id: note.note_id,
                channel: note.channel,
            });
        }
        if note.duration_ticks == 0 {
            return Err(StrumSpecError::ZeroDurationInput {
                note_id: note.note_id,
            });
        }
    }
    Ok(())
}

fn apply_tension_warp(u: f64, tension: f64) -> f64 {
    if tension >= 0.0 {
        u.powf(1.0 + tension * 3.0)
    } else {
        1.0 - (1.0 - u).powf(1.0 + (-tension) * 3.0)
    }
}

pub fn evaluate_spread_curve(
    mode: SpreadCurveMode,
    normalized_pos: f64,
    tension: f64,
) -> Result<f64, StrumSpecError> {
    if !normalized_pos.is_finite() || !(0.0..=1.0).contains(&normalized_pos) {
        return Err(StrumSpecError::InvalidNormalizedPosition {
            pos: normalized_pos,
        });
    }
    validate_tension(tension)?;
    if normalized_pos == 0.0 {
        return Ok(0.0);
    }
    if normalized_pos == 1.0 {
        return Ok(1.0);
    }
    let curved = match mode {
        SpreadCurveMode::Linear => normalized_pos,
        SpreadCurveMode::TensionPower => apply_tension_warp(normalized_pos, tension),
        SpreadCurveMode::SCurve => {
            let warped = apply_tension_warp(normalized_pos, tension);
            let smooth = warped * warped * (3.0 - 2.0 * warped);
            0.5 * warped + 0.5 * smooth
        }
        SpreadCurveMode::HarpGlissando => {
            let smooth = normalized_pos * normalized_pos * (3.0 - 2.0 * normalized_pos);
            let base = 0.35 * normalized_pos + 0.65 * smooth;
            apply_tension_warp(base, tension * 0.6)
        }
    };
    Ok(curved.clamp(0.0, 1.0))
}

pub fn resolve_stroke_polarity(
    direction: &StrumDirection,
    cluster_index: usize,
    anchor_tick: u64,
) -> Result<StrokePolarity, StrumSpecError> {
    validate_direction(direction)?;
    let polarity = match direction {
        StrumDirection::Down => StrokePolarity::Down,
        StrumDirection::Up => StrokePolarity::Up,
        StrumDirection::AlternateDownFirst => {
            if cluster_index.is_multiple_of(2) {
                StrokePolarity::Down
            } else {
                StrokePolarity::Up
            }
        }
        StrumDirection::AlternateUpFirst => {
            if cluster_index.is_multiple_of(2) {
                StrokePolarity::Up
            } else {
                StrokePolarity::Down
            }
        }
        StrumDirection::BeatAlternate {
            beats_per_bar,
            subdivision_ticks,
        } => {
            let bar_ticks = u64::from(*beats_per_bar).saturating_mul(REFERENCE_PPQ);
            let tick_in_bar = if bar_ticks > 0 {
                anchor_tick % bar_ticks
            } else {
                anchor_tick
            };
            let step_index = tick_in_bar / *subdivision_ticks;
            if step_index.is_multiple_of(2) {
                StrokePolarity::Down
            } else {
                StrokePolarity::Up
            }
        }
        StrumDirection::Pattern(steps) => steps[cluster_index % steps.len()],
    };
    Ok(polarity)
}

pub fn evaluate_velocity_for_string(
    base_velocity: u8,
    string_index: usize,
    string_count: usize,
    spec: &VelocityRampSpec,
) -> Result<u8, StrumSpecError> {
    if base_velocity < MIN_MIDI_VELOCITY || base_velocity > MAX_MIDI_VELOCITY {
        return Err(StrumSpecError::InvalidVelocity {
            note_id: 0,
            velocity: base_velocity,
        });
    }
    validate_velocity_ramp(spec)?;
    let u = if string_count <= 1 {
        0.0
    } else {
        (string_index as f64 / (string_count - 1) as f64).clamp(0.0, 1.0)
    };
    let raw_vel = match &spec.mode {
        VelocityRampMode::Flat => f64::from(base_velocity),
        VelocityRampMode::LinearSlope {
            start_scale,
            end_scale,
        } => {
            let scale = start_scale + (end_scale - start_scale) * u;
            f64::from(base_velocity) * scale
        }
        VelocityRampMode::ExponentialCurve {
            start_scale,
            end_scale,
            tension,
        } => {
            let curved = apply_tension_warp(u, *tension);
            let scale = start_scale + (end_scale - start_scale) * curved;
            f64::from(base_velocity) * scale
        }
        VelocityRampMode::AccentEnds {
            first_boost,
            last_boost,
            inner_scale,
        } => {
            if string_count <= 1 || string_index == 0 {
                f64::from(base_velocity) + f64::from(*first_boost)
            } else if string_index + 1 == string_count {
                f64::from(base_velocity) + f64::from(*last_boost)
            } else {
                f64::from(base_velocity) * inner_scale
            }
        }
    };
    let rounded = raw_vel.round();
    let clamped = rounded.clamp(f64::from(spec.min_velocity), f64::from(spec.max_velocity)) as u8;
    Ok(clamped)
}

pub fn detect_chord_clusters(
    notes: &[StrumNoteInput],
    spec: &ClusterDetectionSpec,
) -> Result<Vec<Vec<StrumNoteInput>>, StrumSpecError> {
    validate_clustering(spec)?;
    validate_notes(notes)?;
    let mut grouped: BTreeMap<Option<u8>, Vec<StrumNoteInput>> = BTreeMap::new();
    for note in notes {
        let key = if spec.group_by_channel {
            Some(note.channel)
        } else {
            None
        };
        grouped.entry(key).or_default().push(*note);
    }

    let mut raw_clusters: Vec<(u64, Option<u8>, Vec<StrumNoteInput>)> = Vec::new();
    for (channel_key, mut bucket) in grouped {
        bucket.sort_by_key(|n| (n.start_tick, n.pitch, n.note_id));
        let mut current: Vec<StrumNoteInput> = Vec::new();
        let mut anchor_tick: u64 = 0;

        for note in bucket {
            if current.is_empty() {
                anchor_tick = note.start_tick;
                current.push(note);
            } else if note.start_tick.saturating_sub(anchor_tick) <= spec.tolerance_ticks {
                current.push(note);
            } else {
                if current.len() >= spec.min_cluster_size {
                    raw_clusters.push((anchor_tick, channel_key, current));
                }
                anchor_tick = note.start_tick;
                current = vec![note];
            }
        }
        if current.len() >= spec.min_cluster_size {
            raw_clusters.push((anchor_tick, channel_key, current));
        }
    }

    raw_clusters.sort_by_key(|(anchor, channel, items)| {
        let first_id = items.first().map_or(0, |n| n.note_id);
        (*anchor, *channel, first_id)
    });

    Ok(raw_clusters
        .into_iter()
        .map(|(_, _, items)| items)
        .collect())
}

fn resolve_effective_spread_ticks(spread: &StrumSpreadSpec, string_count: usize) -> u64 {
    if string_count <= 1 {
        return 0;
    }
    match spread.per_string_ticks {
        Some(step) => {
            let computed = step.saturating_mul((string_count - 1) as u64);
            if spread.total_spread_ticks == 0 {
                computed.min(MAX_SPREAD_TICKS)
            } else {
                computed.min(spread.total_spread_ticks)
            }
        }
        None => spread.total_spread_ticks,
    }
}

fn compute_signed_target_tick(
    anchor_tick: u64,
    offset_ticks: u64,
    effective_spread: u64,
    anchor_mode: StrumAnchorMode,
) -> i128 {
    let signed_anchor = i128::from(anchor_tick);
    let signed_offset = i128::from(offset_ticks);
    let signed_spread = i128::from(effective_spread);
    match anchor_mode {
        StrumAnchorMode::FirstNoteOnBeat => signed_anchor + signed_offset,
        StrumAnchorMode::LastNoteOnBeat => signed_anchor - signed_spread + signed_offset,
        StrumAnchorMode::CenteredOnBeat => signed_anchor - (signed_spread / 2) + signed_offset,
    }
}

pub fn apply_strum_spec(
    notes: &[StrumNoteInput],
    config: &StrumEngineConfig,
) -> Result<StrumApplyReport, StrumSpecError> {
    config.validate()?;
    validate_notes(notes)?;

    let raw_clusters = detect_chord_clusters(notes, &config.clustering)?;
    let mut cluster_membership: BTreeMap<u64, (usize, usize, StrokePolarity, u64, u64, bool)> =
        BTreeMap::new();
    let mut detected_clusters: Vec<DetectedChordCluster> = Vec::with_capacity(raw_clusters.len());
    let mut cluster_min_start_by_group: BTreeMap<Option<u8>, Vec<(usize, u64)>> = BTreeMap::new();

    for (cluster_index, mut cluster_notes) in raw_clusters.into_iter().enumerate() {
        let anchor_tick = cluster_notes
            .iter()
            .map(|n| n.start_tick)
            .min()
            .map_or(0, |v| v);
        let max_source_start = cluster_notes
            .iter()
            .map(|n| n.start_tick)
            .max()
            .map_or(anchor_tick, |v| v);
        let min_pitch = cluster_notes.iter().map(|n| n.pitch).min().map_or(0, |v| v);
        let max_pitch = cluster_notes.iter().map(|n| n.pitch).max().map_or(0, |v| v);
        let group_channel = if config.clustering.group_by_channel {
            cluster_notes.first().map(|n| n.channel)
        } else {
            None
        };

        let polarity = resolve_stroke_polarity(&config.direction, cluster_index, anchor_tick)?;
        match polarity {
            StrokePolarity::Down => {
                cluster_notes.sort_by_key(|n| (n.pitch, n.start_tick, n.note_id));
            }
            StrokePolarity::Up => {
                cluster_notes.sort_by(|a, b| {
                    b.pitch
                        .cmp(&a.pitch)
                        .then_with(|| a.start_tick.cmp(&b.start_tick))
                        .then_with(|| a.note_id.cmp(&b.note_id))
                });
            }
        }

        let count = cluster_notes.len();
        let effective_spread = resolve_effective_spread_ticks(&config.spread, count);
        let mut signed_targets: Vec<i128> = Vec::with_capacity(count);
        let mut min_signed_target: i128 = 0;

        for string_idx in 0..count {
            let norm_pos = if count <= 1 {
                0.0
            } else {
                string_idx as f64 / (count - 1) as f64
            };
            let curved =
                evaluate_spread_curve(config.spread.curve_mode, norm_pos, config.spread.tension)?;
            let offset_ticks = (curved * effective_spread as f64).round() as u64;
            let signed_target = compute_signed_target_tick(
                anchor_tick,
                offset_ticks,
                effective_spread,
                config.spread.anchor_mode,
            );
            if signed_target < min_signed_target {
                min_signed_target = signed_target;
            }
            signed_targets.push(signed_target);
        }

        let group_shift = if !config.spread.clamp_negative_to_zero && min_signed_target < 0 {
            -min_signed_target
        } else {
            0
        };

        let mut ordered_ids = Vec::with_capacity(count);
        let mut cluster_min_resulting_start = u64::MAX;

        for (string_idx, note) in cluster_notes.iter().enumerate() {
            let adjusted = signed_targets[string_idx] + group_shift;
            let (new_start, clamped_zero) = if adjusted < 0 {
                (0, true)
            } else if adjusted > i128::from(u64::MAX) {
                (u64::MAX, false)
            } else {
                (
                    adjusted as u64,
                    group_shift > 0 && signed_targets[string_idx] < 0,
                )
            };
            if new_start < cluster_min_resulting_start {
                cluster_min_resulting_start = new_start;
            }
            let new_vel = evaluate_velocity_for_string(
                note.velocity,
                string_idx,
                count,
                &config.velocity_ramp,
            )?;
            ordered_ids.push(note.note_id);
            cluster_membership.insert(
                note.note_id,
                (
                    cluster_index,
                    string_idx,
                    polarity,
                    new_start,
                    u64::from(new_vel),
                    clamped_zero,
                ),
            );
        }

        cluster_min_start_by_group
            .entry(group_channel)
            .or_default()
            .push((cluster_index, cluster_min_resulting_start));

        detected_clusters.push(DetectedChordCluster {
            cluster_index,
            anchor_tick,
            source_span_ticks: max_source_start.saturating_sub(anchor_tick),
            channel: group_channel,
            polarity,
            effective_spread_ticks: effective_spread,
            note_ids_in_stroke_order: ordered_ids,
            min_pitch,
            max_pitch,
        });
    }

    let mut next_cluster_start_lookup: BTreeMap<usize, u64> = BTreeMap::new();
    for entries in cluster_min_start_by_group.values() {
        for pair in entries.windows(2) {
            next_cluster_start_lookup.insert(pair[0].0, pair[1].1);
        }
    }

    let mut result_notes = Vec::with_capacity(notes.len());
    let mut diagnostics = Vec::new();
    let mut untouched_solo_count: usize = 0;
    let mut end_preserve_floor_hits: usize = 0;
    let mut zero_tick_clamp_hits: usize = 0;
    let mut overlap_trim_hits: usize = 0;

    for note in notes {
        let Some((cluster_idx, string_idx, polarity, new_start, new_vel_u64, zero_clamped)) =
            cluster_membership.get(&note.note_id).copied()
        else {
            untouched_solo_count += 1;
            result_notes.push(StrummedNote {
                note_id: note.note_id,
                pitch: note.pitch,
                channel: note.channel,
                original_start_tick: note.start_tick,
                original_duration_ticks: note.duration_ticks,
                original_velocity: note.velocity,
                start_tick: note.start_tick,
                duration_ticks: note.duration_ticks,
                velocity: note.velocity,
                cluster_index: None,
                string_order_index: None,
                stroke_polarity: None,
                end_preserve_floored: false,
                zero_tick_clamped: false,
            });
            continue;
        };

        if zero_clamped {
            zero_tick_clamp_hits += 1;
            diagnostics.push(StrumDiagnostic {
                note_id: note.note_id,
                kind: StrumDiagnosticKind::ZeroTickClamped,
                message: format!(
                    "音符 {} 因前置锚点展开触及时间轴起点，已钳位至 0 tick",
                    note.note_id
                ),
            });
        }

        let original_end = note.start_tick.saturating_add(note.duration_ticks);
        let mut end_preserve_floored = false;
        let final_duration = match config.duration_protect {
            DurationProtectPolicy::PreserveDuration => note.duration_ticks,
            DurationProtectPolicy::PreserveEndTick { min_duration_ticks } => {
                if original_end > new_start {
                    let remaining = original_end - new_start;
                    if remaining < min_duration_ticks {
                        end_preserve_floored = true;
                        min_duration_ticks
                    } else {
                        remaining
                    }
                } else {
                    end_preserve_floored = true;
                    min_duration_ticks
                }
            }
            DurationProtectPolicy::ClampToNextCluster {
                min_duration_ticks,
                gap_ticks,
            } => {
                let mut target_end = original_end;
                if let Some(next_start) = next_cluster_start_lookup.get(&cluster_idx).copied() {
                    let cap_end = next_start.saturating_sub(gap_ticks);
                    if target_end > cap_end {
                        target_end = cap_end;
                        overlap_trim_hits += 1;
                        diagnostics.push(StrumDiagnostic {
                            note_id: note.note_id,
                            kind: StrumDiagnosticKind::NextClusterOverlapTrimmed,
                            message: format!(
                                "音符 {} 尾音已按下一和弦簇起点裁剪至 {} tick 以避免重叠",
                                note.note_id, cap_end
                            ),
                        });
                    }
                }
                if target_end > new_start {
                    let remaining = target_end - new_start;
                    if remaining < min_duration_ticks {
                        end_preserve_floored = true;
                        min_duration_ticks
                    } else {
                        remaining
                    }
                } else {
                    end_preserve_floored = true;
                    min_duration_ticks
                }
            }
        };

        if end_preserve_floored {
            end_preserve_floor_hits += 1;
            diagnostics.push(StrumDiagnostic {
                note_id: note.note_id,
                kind: StrumDiagnosticKind::EndPreserveFloorApplied,
                message: format!(
                    "音符 {} 触发防截断保护，时值已保底为 {} ticks",
                    note.note_id, final_duration
                ),
            });
        }

        result_notes.push(StrummedNote {
            note_id: note.note_id,
            pitch: note.pitch,
            channel: note.channel,
            original_start_tick: note.start_tick,
            original_duration_ticks: note.duration_ticks,
            original_velocity: note.velocity,
            start_tick: new_start,
            duration_ticks: final_duration,
            velocity: new_vel_u64 as u8,
            cluster_index: Some(cluster_idx),
            string_order_index: Some(string_idx),
            stroke_polarity: Some(polarity),
            end_preserve_floored,
            zero_tick_clamped: zero_clamped,
        });
    }

    result_notes.sort_by_key(|n| (n.start_tick, n.pitch, n.note_id));

    Ok(StrumApplyReport {
        notes: result_notes,
        clusters: detected_clusters,
        diagnostics,
        untouched_solo_count,
        end_preserve_floor_hits,
        zero_tick_clamp_hits,
        overlap_trim_hits,
    })
}

#[cfg(test)]
mod tests;
