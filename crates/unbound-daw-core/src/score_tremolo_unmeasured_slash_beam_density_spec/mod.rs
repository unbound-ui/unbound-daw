use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SLASH_COUNT: u8 = 1;
const MAX_SLASH_COUNT: u8 = 3;
const MAX_SLASH_ANGLE_DEG: f64 = 45.0;
const MIN_SLASH_ANGLE_DEG: f64 = 5.0;
const MIN_HALF_STUB_RATIO: f64 = 0.1;
const MAX_HALF_STUB_RATIO: f64 = 0.45;
const MIN_TEMPO_BPM: f64 = 1.0;
const MAX_TEMPO_BPM: f64 = 600.0;
const DEFAULT_STAFF_SPACE_PT: f64 = 7.0;
const DEFAULT_BASE_STEM_LENGTH_SP: f64 = 3.5;
const DEFAULT_SLASH_WIDTH_SP: f64 = 1.35;
const DEFAULT_SLASH_THICKNESS_SP: f64 = 0.42;
const DEFAULT_SLASH_SPACING_SP: f64 = 0.72;
const DEFAULT_SLASH_ANGLE_DEG: f64 = 24.0;
const DEFAULT_NOTEHEAD_CLEARANCE_SP: f64 = 0.65;
const DEFAULT_STEM_TIP_CLEARANCE_SP: f64 = 0.55;
const DEFAULT_FLAG_CLEARANCE_SP: f64 = 0.85;
const DEFAULT_BEAM_THICKNESS_SP: f64 = 0.5;
const DEFAULT_BEAM_SPACING_SP: f64 = 0.25;
const DEFAULT_HALF_BEAM_STUB_RATIO: f64 = 0.28;
const DEFAULT_MAX_BEAM_SLOPE: f64 = 0.25;
const DEFAULT_UNMEASURED_THRESHOLD_HZ: f64 = 10.0;
const DEFAULT_MAX_SAFE_DENSITY_HZ: f64 = 24.0;
const DEFAULT_FULL_BEAM_STEM_GAP_SP: f64 = 0.55;
const DEFAULT_HALF_BEAM_STEM_GAP_SP: f64 = 0.35;
const PRIMARY_BEAT_VELOCITY_SCALE: f64 = 1.0;
const SECONDARY_BEAT_VELOCITY_SCALE: f64 = 0.86;
const UNMEASURED_MIN_VELOCITY_SCALE: f64 = 0.78;
const DENSE_THRESHOLD_HZ: f64 = 12.0;
const MODERATE_THRESHOLD_HZ: f64 = 6.0;
const EXTREME_THRESHOLD_HZ: f64 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TremoloSide {
    First,
    Second,
}

impl TremoloSide {
    fn label(self) -> &'static str {
        match self {
            Self::First => "起始音组",
            Self::Second => "目标音组",
        }
    }

    fn toggle(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TremoloMode {
    Measured,
    Unmeasured,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeamConnectionMode {
    HalfConnected,
    FullyConnected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TremoloDensityLevel {
    Sparse,
    Moderate,
    Dense,
    Extreme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SubdivisionNoteValue {
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl SubdivisionNoteValue {
    pub fn slash_count(self) -> u8 {
        match self {
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
        }
    }

    pub fn divisor_per_quarter(self) -> u32 {
        match self {
            Self::Eighth => 2,
            Self::Sixteenth => 4,
            Self::ThirtySecond => 8,
        }
    }

    pub fn from_slash_count(count: u8) -> Result<Self, TremoloSpecError> {
        match count {
            1 => Ok(Self::Eighth),
            2 => Ok(Self::Sixteenth),
            3 => Ok(Self::ThirtySecond),
            _ => Err(TremoloSpecError::InvalidSlashCount { count }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TremoloSpecError {
    InvalidSlashCount {
        count: u8,
    },
    InvalidDurationTicks {
        ticks: u64,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidTempoBpm {
        bpm: f64,
    },
    InvalidStaffSpace {
        staff_space_pt: f64,
    },
    InvalidStemLength {
        stem_length_sp: f64,
    },
    InvalidSlashAngle {
        angle_deg: f64,
    },
    InvalidGapRatio {
        ratio: f64,
    },
    InvalidBeamThickness {
        thickness_sp: f64,
    },
    InvalidBeamSpacing {
        spacing_sp: f64,
    },
    InvalidUnmeasuredThreshold {
        threshold_hz: f64,
    },
    InvalidSafeDensityLimit {
        limit_hz: f64,
    },
    InvalidNoteheadSpan {
        span_sp: f64,
    },
    EmptyChordPitches {
        side: TremoloSide,
    },
    DurationHalvingMismatch {
        first_ticks: u64,
        second_ticks: u64,
        target_ticks: u64,
    },
    SubdivisionNotDivisible {
        written_ticks: u64,
        step_ticks: u64,
    },
    DensityLimitExceeded {
        hits_per_sec: f64,
        limit_hz: f64,
    },
}

impl fmt::Display for TremoloSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSlashCount { count } => {
                write!(f, "震音斜杠数量无效：{count}，仅支持 1 至 3 杠")
            }
            Self::InvalidDurationTicks { ticks } => {
                write!(f, "音符时值 Tick 必须大于 0，当前值为 {ticks}")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符分辨率 PPQ 必须大于 0，当前值为 {ppq}")
            }
            Self::InvalidTempoBpm { bpm } => {
                write!(
                    f,
                    "速度 BPM 必须为有限数值且位于 {MIN_TEMPO_BPM} 至 {MAX_TEMPO_BPM} 之间，当前值为 {bpm}"
                )
            }
            Self::InvalidStaffSpace { staff_space_pt } => {
                write!(
                    f,
                    "谱线间距（pt）必须为正有限数值，当前值为 {staff_space_pt}"
                )
            }
            Self::InvalidStemLength { stem_length_sp } => {
                write!(
                    f,
                    "基础符干长度（谱间）必须为正有限数值，当前值为 {stem_length_sp}"
                )
            }
            Self::InvalidSlashAngle { angle_deg } => {
                write!(
                    f,
                    "震音斜杠倾角必须在 {MIN_SLASH_ANGLE_DEG} 至 {MAX_SLASH_ANGLE_DEG} 度之间，当前值为 {angle_deg}"
                )
            }
            Self::InvalidGapRatio { ratio } => {
                write!(
                    f,
                    "半连符杠短柄比例必须在 {MIN_HALF_STUB_RATIO} 至 {MAX_HALF_STUB_RATIO} 之间，当前值为 {ratio}"
                )
            }
            Self::InvalidBeamThickness { thickness_sp } => {
                write!(
                    f,
                    "符杠厚度（谱间）必须为正有限数值，当前值为 {thickness_sp}"
                )
            }
            Self::InvalidBeamSpacing { spacing_sp } => {
                write!(f, "符杠间距（谱间）必须为正有限数值，当前值为 {spacing_sp}")
            }
            Self::InvalidUnmeasuredThreshold { threshold_hz } => {
                write!(
                    f,
                    "无节拍震音速度阈值（次/秒）必须为正有限数值，当前值为 {threshold_hz}"
                )
            }
            Self::InvalidSafeDensityLimit { limit_hz } => {
                write!(
                    f,
                    "安全播放事件密度上限（次/秒）必须为正有限数值，当前值为 {limit_hz}"
                )
            }
            Self::InvalidNoteheadSpan { span_sp } => {
                write!(
                    f,
                    "双音交替震音横向跨度（谱间）必须大于 0，当前值为 {span_sp}"
                )
            }
            Self::EmptyChordPitches { side } => {
                write!(f, "双音交替震音的{}音高列表不能为空", side.label())
            }
            Self::DurationHalvingMismatch {
                first_ticks,
                second_ticks,
                target_ticks,
            } => {
                write!(
                    f,
                    "双音交替震音时值折半校验失败：起始 {first_ticks} Tick、目标 {second_ticks} Tick、总时值 {target_ticks} Tick 不一致"
                )
            }
            Self::SubdivisionNotDivisible {
                written_ticks,
                step_ticks,
            } => {
                write!(
                    f,
                    "时值 {written_ticks} Tick 无法按细分步长 {step_ticks} Tick 整除"
                )
            }
            Self::DensityLimitExceeded {
                hits_per_sec,
                limit_hz,
            } => {
                write!(
                    f,
                    "展开事件密度 {hits_per_sec:.2} 次/秒 超出安全上限 {limit_hz:.2} 次/秒"
                )
            }
        }
    }
}

impl std::error::Error for TremoloSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct EngravingMetrics {
    pub staff_space_pt: f64,
    pub base_stem_length_sp: f64,
    pub slash_width_sp: f64,
    pub slash_thickness_sp: f64,
    pub slash_spacing_sp: f64,
    pub slash_angle_deg: f64,
    pub notehead_clearance_sp: f64,
    pub stem_tip_clearance_sp: f64,
    pub flag_clearance_sp: f64,
    pub beam_thickness_sp: f64,
    pub beam_spacing_sp: f64,
    pub half_beam_stub_ratio: f64,
    pub max_beam_slope: f64,
    pub unmeasured_tempo_threshold_hz: f64,
    pub max_safe_density_hz: f64,
}

impl Default for EngravingMetrics {
    fn default() -> Self {
        Self {
            staff_space_pt: DEFAULT_STAFF_SPACE_PT,
            base_stem_length_sp: DEFAULT_BASE_STEM_LENGTH_SP,
            slash_width_sp: DEFAULT_SLASH_WIDTH_SP,
            slash_thickness_sp: DEFAULT_SLASH_THICKNESS_SP,
            slash_spacing_sp: DEFAULT_SLASH_SPACING_SP,
            slash_angle_deg: DEFAULT_SLASH_ANGLE_DEG,
            notehead_clearance_sp: DEFAULT_NOTEHEAD_CLEARANCE_SP,
            stem_tip_clearance_sp: DEFAULT_STEM_TIP_CLEARANCE_SP,
            flag_clearance_sp: DEFAULT_FLAG_CLEARANCE_SP,
            beam_thickness_sp: DEFAULT_BEAM_THICKNESS_SP,
            beam_spacing_sp: DEFAULT_BEAM_SPACING_SP,
            half_beam_stub_ratio: DEFAULT_HALF_BEAM_STUB_RATIO,
            max_beam_slope: DEFAULT_MAX_BEAM_SLOPE,
            unmeasured_tempo_threshold_hz: DEFAULT_UNMEASURED_THRESHOLD_HZ,
            max_safe_density_hz: DEFAULT_MAX_SAFE_DENSITY_HZ,
        }
    }
}

impl EngravingMetrics {
    pub fn validate(&self) -> Result<(), TremoloSpecError> {
        if !self.staff_space_pt.is_finite() || self.staff_space_pt <= 0.0 {
            return Err(TremoloSpecError::InvalidStaffSpace {
                staff_space_pt: self.staff_space_pt,
            });
        }
        if !self.base_stem_length_sp.is_finite() || self.base_stem_length_sp <= 0.0 {
            return Err(TremoloSpecError::InvalidStemLength {
                stem_length_sp: self.base_stem_length_sp,
            });
        }
        if !self.slash_angle_deg.is_finite()
            || self.slash_angle_deg < MIN_SLASH_ANGLE_DEG
            || self.slash_angle_deg > MAX_SLASH_ANGLE_DEG
        {
            return Err(TremoloSpecError::InvalidSlashAngle {
                angle_deg: self.slash_angle_deg,
            });
        }
        if !self.half_beam_stub_ratio.is_finite()
            || self.half_beam_stub_ratio < MIN_HALF_STUB_RATIO
            || self.half_beam_stub_ratio > MAX_HALF_STUB_RATIO
        {
            return Err(TremoloSpecError::InvalidGapRatio {
                ratio: self.half_beam_stub_ratio,
            });
        }
        if !self.beam_thickness_sp.is_finite() || self.beam_thickness_sp <= 0.0 {
            return Err(TremoloSpecError::InvalidBeamThickness {
                thickness_sp: self.beam_thickness_sp,
            });
        }
        if !self.beam_spacing_sp.is_finite() || self.beam_spacing_sp <= 0.0 {
            return Err(TremoloSpecError::InvalidBeamSpacing {
                spacing_sp: self.beam_spacing_sp,
            });
        }
        if !self.unmeasured_tempo_threshold_hz.is_finite()
            || self.unmeasured_tempo_threshold_hz <= 0.0
        {
            return Err(TremoloSpecError::InvalidUnmeasuredThreshold {
                threshold_hz: self.unmeasured_tempo_threshold_hz,
            });
        }
        if !self.max_safe_density_hz.is_finite() || self.max_safe_density_hz <= 0.0 {
            return Err(TremoloSpecError::InvalidSafeDensityLimit {
                limit_hz: self.max_safe_density_hz,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SingleNoteTremoloInput {
    pub midi_pitch: u8,
    pub written_ticks: u64,
    pub ppq: u32,
    pub tempo_bpm: f64,
    pub slash_count: u8,
    pub stem_direction: StemDirection,
    pub notehead_x_sp: f64,
    pub notehead_y_sp: f64,
    pub force_unmeasured: bool,
    pub has_flag: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TremoloSlashGeometry {
    pub index: u8,
    pub center_x_sp: f64,
    pub center_y_sp: f64,
    pub start_x_sp: f64,
    pub start_y_sp: f64,
    pub end_x_sp: f64,
    pub end_y_sp: f64,
    pub thickness_pt: f64,
    pub angle_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SingleNoteTremoloLayout {
    pub mode: TremoloMode,
    pub requested_slashes: u8,
    pub effective_slashes: u8,
    pub subdivision: SubdivisionNoteValue,
    pub stem_direction: StemDirection,
    pub base_stem_length_sp: f64,
    pub required_stem_length_sp: f64,
    pub stem_extension_sp: f64,
    pub stem_extension_pt: f64,
    pub slash_stack_height_sp: f64,
    pub slashes: Vec<TremoloSlashGeometry>,
    pub effective_hits_per_sec: f64,
    pub density_level: TremoloDensityLevel,
    pub exceeds_unmeasured_threshold: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordVoiceGroup {
    pub side: TremoloSide,
    pub pitches: Vec<u8>,
    pub written_ticks: u64,
    pub notehead_x_sp: f64,
    pub anchor_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FingeredTremoloInput {
    pub first: ChordVoiceGroup,
    pub second: ChordVoiceGroup,
    pub target_span_ticks: u64,
    pub ppq: u32,
    pub tempo_bpm: f64,
    pub slash_count: u8,
    pub stem_direction: StemDirection,
    pub connection_mode: BeamConnectionMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TremoloBeamSegment {
    pub index: u8,
    pub is_full_connected: bool,
    pub start_x_sp: f64,
    pub start_y_sp: f64,
    pub end_x_sp: f64,
    pub end_y_sp: f64,
    pub thickness_sp: f64,
    pub thickness_pt: f64,
    pub gap_from_stem_sp: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurationHalvingCheck {
    pub target_span_ticks: u64,
    pub first_written_ticks: u64,
    pub second_written_ticks: u64,
    pub target_half_ticks: u64,
    pub is_balanced: bool,
    pub is_halved_notation: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FingeredTremoloLayout {
    pub connection_mode: BeamConnectionMode,
    pub slash_count: u8,
    pub subdivision: SubdivisionNoteValue,
    pub stem_direction: StemDirection,
    pub beam_slope: f64,
    pub horizontal_span_sp: f64,
    pub inner_clear_gap_sp: f64,
    pub first_stem_length_sp: f64,
    pub second_stem_length_sp: f64,
    pub stem_extension_sp: f64,
    pub segments: Vec<TremoloBeamSegment>,
    pub halving_check: DurationHalvingCheck,
    pub effective_hits_per_sec: f64,
    pub density_level: TremoloDensityLevel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpandedTremoloEvent {
    pub step_index: u32,
    pub tick_offset: u64,
    pub duration_ticks: u64,
    pub time_offset_ms: f64,
    pub pitches: Vec<u8>,
    pub source_side: TremoloSide,
    pub velocity_scale: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TremoloDensityReport {
    pub mode: TremoloMode,
    pub total_events: usize,
    pub duration_seconds: f64,
    pub events_per_beat: f64,
    pub events_per_second: f64,
    pub min_inter_onset_ms: f64,
    pub density_level: TremoloDensityLevel,
    pub exceeds_safe_limit: bool,
    pub pitch_hit_counts: BTreeMap<u8, usize>,
    pub unique_pitches: BTreeSet<u8>,
    pub events: Vec<ExpandedTremoloEvent>,
}

fn validate_timing(ticks: u64, ppq: u32, bpm: f64) -> Result<(), TremoloSpecError> {
    if ticks == 0 {
        return Err(TremoloSpecError::InvalidDurationTicks { ticks });
    }
    if ppq == 0 {
        return Err(TremoloSpecError::InvalidPpq { ppq });
    }
    if !bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm) {
        return Err(TremoloSpecError::InvalidTempoBpm { bpm });
    }
    Ok(())
}

fn subdivision_step_ticks(ppq: u32, subdivision: SubdivisionNoteValue) -> u64 {
    let divisor = u64::from(subdivision.divisor_per_quarter());
    let raw = u64::from(ppq) / divisor;
    raw.max(1)
}

fn hits_per_second_for(tempo_bpm: f64, subdivision: SubdivisionNoteValue) -> f64 {
    let beats_per_sec = tempo_bpm / 60.0;
    beats_per_sec * f64::from(subdivision.divisor_per_quarter())
}

fn ticks_to_ms(ticks: u64, ppq: u32, tempo_bpm: f64) -> f64 {
    let beats = ticks as f64 / f64::from(ppq);
    beats * (60_000.0 / tempo_bpm)
}

pub fn classify_density(hits_per_sec: f64) -> TremoloDensityLevel {
    if hits_per_sec >= EXTREME_THRESHOLD_HZ {
        TremoloDensityLevel::Extreme
    } else if hits_per_sec >= DENSE_THRESHOLD_HZ {
        TremoloDensityLevel::Dense
    } else if hits_per_sec >= MODERATE_THRESHOLD_HZ {
        TremoloDensityLevel::Moderate
    } else {
        TremoloDensityLevel::Sparse
    }
}

pub fn resolve_tremolo_mode(
    slash_count: u8,
    tempo_bpm: f64,
    force_unmeasured: bool,
    metrics: &EngravingMetrics,
) -> Result<(TremoloMode, u8, f64), TremoloSpecError> {
    metrics.validate()?;
    if !tempo_bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&tempo_bpm) {
        return Err(TremoloSpecError::InvalidTempoBpm { bpm: tempo_bpm });
    }
    let subdivision = SubdivisionNoteValue::from_slash_count(slash_count)?;
    let hits_per_sec = hits_per_second_for(tempo_bpm, subdivision);
    let exceeds = hits_per_sec >= metrics.unmeasured_tempo_threshold_hz;
    if force_unmeasured || (slash_count == MAX_SLASH_COUNT && exceeds) {
        Ok((TremoloMode::Unmeasured, MAX_SLASH_COUNT, hits_per_sec))
    } else {
        Ok((TremoloMode::Measured, slash_count, hits_per_sec))
    }
}

pub fn layout_single_note_tremolo(
    input: &SingleNoteTremoloInput,
    metrics: &EngravingMetrics,
) -> Result<SingleNoteTremoloLayout, TremoloSpecError> {
    validate_timing(input.written_ticks, input.ppq, input.tempo_bpm)?;
    let (mode, effective_slashes, hits_per_sec) = resolve_tremolo_mode(
        input.slash_count,
        input.tempo_bpm,
        input.force_unmeasured,
        metrics,
    )?;
    let subdivision = SubdivisionNoteValue::from_slash_count(effective_slashes)?;
    let angle_rad = metrics.slash_angle_deg.to_radians();
    let half_w = metrics.slash_width_sp * 0.5;
    let dx = half_w * angle_rad.cos();
    let dy = half_w * angle_rad.sin();
    let stack_height = if effective_slashes <= MIN_SLASH_COUNT {
        metrics.slash_thickness_sp
    } else {
        f64::from(effective_slashes - 1) * metrics.slash_spacing_sp + metrics.slash_thickness_sp
    };
    let tip_clearance = if input.has_flag {
        metrics.stem_tip_clearance_sp + metrics.flag_clearance_sp
    } else {
        metrics.stem_tip_clearance_sp
    };
    let required_stem = (metrics.notehead_clearance_sp + stack_height + tip_clearance)
        .max(metrics.base_stem_length_sp);
    let stem_extension_sp = (required_stem - metrics.base_stem_length_sp).max(0.0);
    let dir_sign = match input.stem_direction {
        StemDirection::Up => 1.0,
        StemDirection::Down => -1.0,
    };
    let stem_tip_y = input.notehead_y_sp + dir_sign * required_stem;
    let anchor_end_y = stem_tip_y - dir_sign * tip_clearance;
    let mut slashes = Vec::with_capacity(usize::from(effective_slashes));
    for idx in 0..effective_slashes {
        let offset = f64::from(idx) * metrics.slash_spacing_sp;
        let center_y = anchor_end_y - dir_sign * (metrics.slash_thickness_sp * 0.5 + offset);
        let center_x = input.notehead_x_sp;
        slashes.push(TremoloSlashGeometry {
            index: idx,
            center_x_sp: center_x,
            center_y_sp: center_y,
            start_x_sp: center_x - dx,
            start_y_sp: center_y - dy,
            end_x_sp: center_x + dx,
            end_y_sp: center_y + dy,
            thickness_pt: metrics.slash_thickness_sp * metrics.staff_space_pt,
            angle_deg: metrics.slash_angle_deg,
        });
    }
    let exceeds_unmeasured_threshold = hits_per_sec >= metrics.unmeasured_tempo_threshold_hz;
    Ok(SingleNoteTremoloLayout {
        mode,
        requested_slashes: input.slash_count,
        effective_slashes,
        subdivision,
        stem_direction: input.stem_direction,
        base_stem_length_sp: metrics.base_stem_length_sp,
        required_stem_length_sp: required_stem,
        stem_extension_sp,
        stem_extension_pt: stem_extension_sp * metrics.staff_space_pt,
        slash_stack_height_sp: stack_height,
        slashes,
        effective_hits_per_sec: hits_per_sec,
        density_level: classify_density(hits_per_sec),
        exceeds_unmeasured_threshold,
    })
}

pub fn verify_duration_halving(
    first_ticks: u64,
    second_ticks: u64,
    target_span_ticks: u64,
) -> Result<DurationHalvingCheck, TremoloSpecError> {
    if target_span_ticks == 0 {
        return Err(TremoloSpecError::InvalidDurationTicks {
            ticks: target_span_ticks,
        });
    }
    if first_ticks == 0 {
        return Err(TremoloSpecError::InvalidDurationTicks { ticks: first_ticks });
    }
    if second_ticks == 0 {
        return Err(TremoloSpecError::InvalidDurationTicks {
            ticks: second_ticks,
        });
    }
    let is_balanced = first_ticks == second_ticks;
    let target_half_ticks = target_span_ticks / 2;
    let is_full_written = first_ticks == target_span_ticks && second_ticks == target_span_ticks;
    let is_halved_notation = target_span_ticks % 2 == 0
        && first_ticks == target_half_ticks
        && second_ticks == target_half_ticks;
    if !is_balanced || (!is_full_written && !is_halved_notation) {
        return Err(TremoloSpecError::DurationHalvingMismatch {
            first_ticks,
            second_ticks,
            target_ticks: target_span_ticks,
        });
    }
    Ok(DurationHalvingCheck {
        target_span_ticks,
        first_written_ticks: first_ticks,
        second_written_ticks: second_ticks,
        target_half_ticks,
        is_balanced,
        is_halved_notation,
    })
}

pub fn layout_fingered_tremolo(
    input: &FingeredTremoloInput,
    metrics: &EngravingMetrics,
) -> Result<FingeredTremoloLayout, TremoloSpecError> {
    metrics.validate()?;
    validate_timing(input.target_span_ticks, input.ppq, input.tempo_bpm)?;
    if input.first.pitches.is_empty() {
        return Err(TremoloSpecError::EmptyChordPitches {
            side: input.first.side,
        });
    }
    if input.second.pitches.is_empty() {
        return Err(TremoloSpecError::EmptyChordPitches {
            side: input.second.side,
        });
    }
    let subdivision = SubdivisionNoteValue::from_slash_count(input.slash_count)?;
    let halving_check = verify_duration_halving(
        input.first.written_ticks,
        input.second.written_ticks,
        input.target_span_ticks,
    )?;
    let horizontal_span_sp = (input.second.notehead_x_sp - input.first.notehead_x_sp).abs();
    if !horizontal_span_sp.is_finite() || horizontal_span_sp <= 0.0 {
        return Err(TremoloSpecError::InvalidNoteheadSpan {
            span_sp: horizontal_span_sp,
        });
    }
    let raw_slope = (input.second.anchor_y_sp - input.first.anchor_y_sp) / horizontal_span_sp;
    let beam_slope = raw_slope.clamp(-metrics.max_beam_slope, metrics.max_beam_slope);
    let beam_stack_height = f64::from(input.slash_count) * metrics.beam_thickness_sp
        + f64::from(input.slash_count.saturating_sub(1)) * metrics.beam_spacing_sp;
    let required_stem =
        (metrics.notehead_clearance_sp + beam_stack_height + metrics.stem_tip_clearance_sp)
            .max(metrics.base_stem_length_sp);
    let stem_extension_sp = (required_stem - metrics.base_stem_length_sp).max(0.0);
    let dir_sign = match input.stem_direction {
        StemDirection::Up => 1.0,
        StemDirection::Down => -1.0,
    };
    let start_x = input.first.notehead_x_sp.min(input.second.notehead_x_sp);
    let end_x = input.first.notehead_x_sp.max(input.second.notehead_x_sp);
    let first_tip_y = input.first.anchor_y_sp + dir_sign * required_stem;
    let second_tip_y = input.second.anchor_y_sp + dir_sign * required_stem;
    let mid_y = (first_tip_y + second_tip_y) * 0.5;
    let clamped_start_y = mid_y - beam_slope * (horizontal_span_sp * 0.5);
    let clamped_end_y = mid_y + beam_slope * (horizontal_span_sp * 0.5);
    let first_stem_length_sp =
        ((clamped_start_y - input.first.anchor_y_sp) * dir_sign).max(required_stem);
    let second_stem_length_sp =
        ((clamped_end_y - input.second.anchor_y_sp) * dir_sign).max(required_stem);
    let inner_clear_gap_sp = match input.connection_mode {
        BeamConnectionMode::FullyConnected => DEFAULT_FULL_BEAM_STEM_GAP_SP,
        BeamConnectionMode::HalfConnected => DEFAULT_HALF_BEAM_STEM_GAP_SP,
    };
    let beam_step = metrics.beam_thickness_sp + metrics.beam_spacing_sp;
    let stub_len = horizontal_span_sp * metrics.half_beam_stub_ratio;
    let mut segments = Vec::new();
    for idx in 0..input.slash_count {
        let y_shift = dir_sign * (f64::from(idx) * beam_step);
        let y0 = clamped_start_y - y_shift;
        let y1 = clamped_end_y - y_shift;
        let full_connected = match input.connection_mode {
            BeamConnectionMode::FullyConnected => true,
            BeamConnectionMode::HalfConnected => idx == 0,
        };
        if full_connected {
            let x0 = start_x + inner_clear_gap_sp;
            let x1 = (end_x - inner_clear_gap_sp).max(x0);
            segments.push(TremoloBeamSegment {
                index: idx,
                is_full_connected: true,
                start_x_sp: x0,
                start_y_sp: y0 + beam_slope * inner_clear_gap_sp,
                end_x_sp: x1,
                end_y_sp: y1 - beam_slope * inner_clear_gap_sp,
                thickness_sp: metrics.beam_thickness_sp,
                thickness_pt: metrics.beam_thickness_sp * metrics.staff_space_pt,
                gap_from_stem_sp: inner_clear_gap_sp,
            });
        } else {
            let left_start = start_x + inner_clear_gap_sp;
            let left_end = left_start + stub_len;
            segments.push(TremoloBeamSegment {
                index: idx,
                is_full_connected: false,
                start_x_sp: left_start,
                start_y_sp: y0 + beam_slope * inner_clear_gap_sp,
                end_x_sp: left_end,
                end_y_sp: y0 + beam_slope * (inner_clear_gap_sp + stub_len),
                thickness_sp: metrics.beam_thickness_sp,
                thickness_pt: metrics.beam_thickness_sp * metrics.staff_space_pt,
                gap_from_stem_sp: inner_clear_gap_sp,
            });
            let right_end = end_x - inner_clear_gap_sp;
            let right_start = right_end - stub_len;
            segments.push(TremoloBeamSegment {
                index: idx,
                is_full_connected: false,
                start_x_sp: right_start,
                start_y_sp: y1 - beam_slope * (inner_clear_gap_sp + stub_len),
                end_x_sp: right_end,
                end_y_sp: y1 - beam_slope * inner_clear_gap_sp,
                thickness_sp: metrics.beam_thickness_sp,
                thickness_pt: metrics.beam_thickness_sp * metrics.staff_space_pt,
                gap_from_stem_sp: inner_clear_gap_sp,
            });
        }
    }
    let effective_hits_per_sec = hits_per_second_for(input.tempo_bpm, subdivision);
    Ok(FingeredTremoloLayout {
        connection_mode: input.connection_mode,
        slash_count: input.slash_count,
        subdivision,
        stem_direction: input.stem_direction,
        beam_slope,
        horizontal_span_sp,
        inner_clear_gap_sp,
        first_stem_length_sp,
        second_stem_length_sp,
        stem_extension_sp,
        segments,
        halving_check,
        effective_hits_per_sec,
        density_level: classify_density(effective_hits_per_sec),
    })
}

fn build_density_report(
    mode: TremoloMode,
    total_ticks: u64,
    ppq: u32,
    tempo_bpm: f64,
    events: Vec<ExpandedTremoloEvent>,
    metrics: &EngravingMetrics,
) -> TremoloDensityReport {
    let duration_seconds = ticks_to_ms(total_ticks, ppq, tempo_bpm) / 1000.0;
    let beats = total_ticks as f64 / f64::from(ppq);
    let total_events = events.len();
    let events_per_beat = if beats > 0.0 {
        total_events as f64 / beats
    } else {
        0.0
    };
    let events_per_second = if duration_seconds > 0.0 {
        total_events as f64 / duration_seconds
    } else {
        0.0
    };
    let mut min_inter_onset_ms = if total_events > 0 {
        ticks_to_ms(events[0].duration_ticks, ppq, tempo_bpm)
    } else {
        0.0
    };
    let mut pitch_hit_counts = BTreeMap::new();
    let mut unique_pitches = BTreeSet::new();
    for ev in &events {
        let ev_ms = ticks_to_ms(ev.duration_ticks, ppq, tempo_bpm);
        if ev_ms < min_inter_onset_ms {
            min_inter_onset_ms = ev_ms;
        }
        for &pitch in &ev.pitches {
            *pitch_hit_counts.entry(pitch).or_insert(0) += 1;
            unique_pitches.insert(pitch);
        }
    }
    let density_level = classify_density(events_per_second);
    let exceeds_safe_limit = events_per_second > metrics.max_safe_density_hz;
    TremoloDensityReport {
        mode,
        total_events,
        duration_seconds,
        events_per_beat,
        events_per_second,
        min_inter_onset_ms,
        density_level,
        exceeds_safe_limit,
        pitch_hit_counts,
        unique_pitches,
        events,
    }
}

pub fn expand_single_note_tremolo(
    input: &SingleNoteTremoloInput,
    metrics: &EngravingMetrics,
) -> Result<TremoloDensityReport, TremoloSpecError> {
    validate_timing(input.written_ticks, input.ppq, input.tempo_bpm)?;
    let (mode, effective_slashes, _) = resolve_tremolo_mode(
        input.slash_count,
        input.tempo_bpm,
        input.force_unmeasured,
        metrics,
    )?;
    let subdivision = SubdivisionNoteValue::from_slash_count(effective_slashes)?;
    let step_ticks = subdivision_step_ticks(input.ppq, subdivision);
    if mode == TremoloMode::Measured && input.written_ticks % step_ticks != 0 {
        return Err(TremoloSpecError::SubdivisionNotDivisible {
            written_ticks: input.written_ticks,
            step_ticks,
        });
    }
    let count = (input.written_ticks / step_ticks).max(1);
    let actual_step = input.written_ticks / count;
    let mut events = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let tick_offset = idx * actual_step;
        let duration_ticks = if idx + 1 == count {
            input.written_ticks.saturating_sub(tick_offset)
        } else {
            actual_step
        };
        let velocity_scale = match mode {
            TremoloMode::Measured => {
                if idx % 2 == 0 {
                    PRIMARY_BEAT_VELOCITY_SCALE
                } else {
                    SECONDARY_BEAT_VELOCITY_SCALE
                }
            }
            TremoloMode::Unmeasured => {
                if idx == 0 {
                    PRIMARY_BEAT_VELOCITY_SCALE
                } else if idx % 2 == 0 {
                    SECONDARY_BEAT_VELOCITY_SCALE
                } else {
                    UNMEASURED_MIN_VELOCITY_SCALE
                }
            }
        };
        events.push(ExpandedTremoloEvent {
            step_index: idx as u32,
            tick_offset,
            duration_ticks,
            time_offset_ms: ticks_to_ms(tick_offset, input.ppq, input.tempo_bpm),
            pitches: vec![input.midi_pitch],
            source_side: TremoloSide::First,
            velocity_scale,
        });
    }
    Ok(build_density_report(
        mode,
        input.written_ticks,
        input.ppq,
        input.tempo_bpm,
        events,
        metrics,
    ))
}

pub fn expand_fingered_tremolo(
    input: &FingeredTremoloInput,
    metrics: &EngravingMetrics,
) -> Result<TremoloDensityReport, TremoloSpecError> {
    let layout = layout_fingered_tremolo(input, metrics)?;
    let step_ticks = subdivision_step_ticks(input.ppq, layout.subdivision);
    if input.target_span_ticks % step_ticks != 0 {
        return Err(TremoloSpecError::SubdivisionNotDivisible {
            written_ticks: input.target_span_ticks,
            step_ticks,
        });
    }
    let count = input.target_span_ticks / step_ticks;
    let mut side = TremoloSide::First;
    let mut events = Vec::with_capacity(count as usize);
    for idx in 0..count {
        let tick_offset = idx * step_ticks;
        let pitches = match side {
            TremoloSide::First => input.first.pitches.clone(),
            TremoloSide::Second => input.second.pitches.clone(),
        };
        let velocity_scale = if idx % 2 == 0 {
            PRIMARY_BEAT_VELOCITY_SCALE
        } else {
            SECONDARY_BEAT_VELOCITY_SCALE
        };
        events.push(ExpandedTremoloEvent {
            step_index: idx as u32,
            tick_offset,
            duration_ticks: step_ticks,
            time_offset_ms: ticks_to_ms(tick_offset, input.ppq, input.tempo_bpm),
            pitches,
            source_side: side,
            velocity_scale,
        });
        side = side.toggle();
    }
    let report = build_density_report(
        TremoloMode::Measured,
        input.target_span_ticks,
        input.ppq,
        input.tempo_bpm,
        events,
        metrics,
    );
    if report.exceeds_safe_limit {
        return Err(TremoloSpecError::DensityLimitExceeded {
            hits_per_sec: report.events_per_second,
            limit_hz: metrics.max_safe_density_hz,
        });
    }
    Ok(report)
}

pub fn summarize_density_histogram(
    reports: &[TremoloDensityReport],
) -> BTreeMap<TremoloDensityLevel, usize> {
    let mut histogram = BTreeMap::new();
    for report in reports {
        *histogram.entry(report.density_level).or_insert(0) += 1;
    }
    histogram
}

#[cfg(test)]
mod tests;
