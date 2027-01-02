use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_SLASH_THICKNESS_MILLI: u32 = 500;
const DEFAULT_SLASH_GAP_MILLI: u32 = 250;
const DEFAULT_BEAM_CLEARANCE_MILLI: u32 = 500;
const DEFAULT_NOTEHEAD_CLEARANCE_MILLI: u32 = 750;
const DEFAULT_BEAM_THICKNESS_MILLI: u32 = 500;
const DEFAULT_BEAM_GAP_MILLI: u32 = 250;
const DEFAULT_TWO_NOTE_MIN_GAP_MILLI: u32 = 2400;
const DEFAULT_UNMEASURED_SUBDIV_DENOM: u32 = 32;
const MAX_EFFECTIVE_BEAMS: u8 = 4;
const MAX_SLASH_COUNT: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TremoloKind {
    SingleNote,
    TwoNoteAlternating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WrittenNoteValue {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl WrittenNoteValue {
    pub fn beam_count(self) -> u8 {
        match self {
            Self::Whole | Self::Half | Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
            Self::SixtyFourth => 4,
        }
    }

    pub fn denominator(self) -> u32 {
        match self {
            Self::Whole => 1,
            Self::Half => 2,
            Self::Quarter => 4,
            Self::Eighth => 8,
            Self::Sixteenth => 16,
            Self::ThirtySecond => 32,
            Self::SixtyFourth => 64,
        }
    }

    pub fn base_duration_ticks(self, ppq: u32) -> Result<u32, TremoloSpecError> {
        if ppq == 0 {
            return Err(TremoloSpecError::InvalidPpq);
        }
        let whole_ticks = ppq
            .checked_mul(4)
            .ok_or(TremoloSpecError::DurationOverflow)?;
        let denom = self.denominator();
        if whole_ticks < denom {
            return Err(TremoloSpecError::DurationTooShort {
                denominator: denom,
                ppq,
            });
        }
        Ok(whole_ticks / denom)
    }

    pub fn has_stem(self) -> bool {
        !matches!(self, Self::Whole)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TremoloSlashSpec {
    One,
    Two,
    Three,
    Four,
    UnmeasuredBuzz,
}

impl TremoloSlashSpec {
    pub fn slash_count(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Three => 3,
            Self::Four => 4,
            Self::UnmeasuredBuzz => 3,
        }
    }

    pub fn is_unmeasured(self) -> bool {
        matches!(self, Self::UnmeasuredBuzz)
    }

    pub fn subdivision_denominator(self) -> u32 {
        match self {
            Self::One => 8,
            Self::Two => 16,
            Self::Three => 32,
            Self::Four => 64,
            Self::UnmeasuredBuzz => DEFAULT_UNMEASURED_SUBDIV_DENOM,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemDirection {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TremoloClearanceRules {
    pub slash_thickness_milli: u32,
    pub slash_gap_milli: u32,
    pub beam_clearance_milli: u32,
    pub notehead_clearance_milli: u32,
    pub beam_thickness_milli: u32,
    pub beam_gap_milli: u32,
    pub two_note_min_gap_milli: u32,
}

impl Default for TremoloClearanceRules {
    fn default() -> Self {
        Self {
            slash_thickness_milli: DEFAULT_SLASH_THICKNESS_MILLI,
            slash_gap_milli: DEFAULT_SLASH_GAP_MILLI,
            beam_clearance_milli: DEFAULT_BEAM_CLEARANCE_MILLI,
            notehead_clearance_milli: DEFAULT_NOTEHEAD_CLEARANCE_MILLI,
            beam_thickness_milli: DEFAULT_BEAM_THICKNESS_MILLI,
            beam_gap_milli: DEFAULT_BEAM_GAP_MILLI,
            two_note_min_gap_milli: DEFAULT_TWO_NOTE_MIN_GAP_MILLI,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TremoloRequest {
    pub kind: TremoloKind,
    pub primary_value: WrittenNoteValue,
    pub secondary_value: Option<WrittenNoteValue>,
    pub slash_spec: TremoloSlashSpec,
    pub stem_direction: StemDirection,
    pub stem_length_milli: u32,
    pub horizontal_stem_gap_milli: u32,
    pub primary_pitch: u8,
    pub secondary_pitch: Option<u8>,
    pub velocity: u8,
    pub ppq: u32,
    pub tuplet_actual: u32,
    pub tuplet_normal: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TremoloSlashPlacement {
    pub kind: TremoloKind,
    pub slash_count: u8,
    pub beam_count: u8,
    pub effective_beam_count: u8,
    pub beam_stack_height_milli: u32,
    pub slash_stack_height_milli: u32,
    pub slash_offsets_from_notehead_milli: Vec<u32>,
    pub required_stem_length_milli: u32,
    pub stem_extension_milli: u32,
    pub avoided_primary_beams: bool,
    pub horizontal_gap_sufficient: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TremoloSubdivisionEvent {
    pub index: usize,
    pub offset_tick: u32,
    pub duration_tick: u32,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TremoloPlaybackPlan {
    pub kind: TremoloKind,
    pub is_unmeasured: bool,
    pub total_duration_ticks: u32,
    pub subdivision_step_ticks: u32,
    pub events: Vec<TremoloSubdivisionEvent>,
}

impl TremoloPlaybackPlan {
    pub fn pitch_histogram(&self) -> BTreeMap<u8, usize> {
        let mut counts = BTreeMap::new();
        for event in &self.events {
            let entry = counts.entry(event.pitch).or_insert(0);
            *entry += 1;
        }
        counts
    }

    pub fn unique_offsets(&self) -> BTreeSet<u32> {
        let mut offsets = BTreeSet::new();
        for event in &self.events {
            offsets.insert(event.offset_tick);
        }
        offsets
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TremoloResolvedSpec {
    pub placement: TremoloSlashPlacement,
    pub playback: TremoloPlaybackPlan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TremoloMeasureItem {
    pub measure_index: u32,
    pub beat_index: u32,
    pub request: TremoloRequest,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TremoloAuditIssue {
    pub measure_index: u32,
    pub beat_index: u32,
    pub error: TremoloSpecError,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TremoloBatchAudit {
    pub resolved: Vec<(u32, u32, TremoloResolvedSpec)>,
    pub issues: Vec<TremoloAuditIssue>,
    pub slash_count_distribution: BTreeMap<u8, usize>,
    pub affected_measures: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TremoloSpecError {
    InvalidPpq,
    InvalidTupletRatio {
        actual: u32,
        normal: u32,
    },
    DurationOverflow,
    DurationTooShort {
        denominator: u32,
        ppq: u32,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidPitch {
        pitch: u8,
    },
    MissingSecondaryPitch,
    IdenticalTwoNotePitches {
        pitch: u8,
    },
    UnexpectedSecondaryNote,
    MismatchedTwoNoteDurations {
        primary: WrittenNoteValue,
        secondary: WrittenNoteValue,
    },
    EffectiveBeamCountExceeded {
        beam_count: u8,
        slash_count: u8,
        limit: u8,
    },
    SlashCountOutOfRange {
        slash_count: u8,
    },
    SubdivisionFinerThanNotated {
        written_denominator: u32,
        subdivision_denominator: u32,
    },
    TwoNoteGapTooNarrow {
        gap_milli: u32,
        min_milli: u32,
    },
    InvalidStemDirectionForBeamedNote,
}

impl fmt::Display for TremoloSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq => write!(f, "每四分音符刻度数（PPQ）必须大于零"),
            Self::InvalidTupletRatio { actual, normal } => {
                write!(f, "连音比例无效：实际音符数 {actual}，常规音符数 {normal}")
            }
            Self::DurationOverflow => write!(f, "震音时值刻度计算发生整数溢出"),
            Self::DurationTooShort { denominator, ppq } => {
                write!(f, "时值分母 {denominator} 在 PPQ={ppq} 下不足一个刻度")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值超出范围（1..=127）：{velocity}")
            }
            Self::InvalidPitch { pitch } => {
                write!(f, "MIDI 音高超出范围（0..=127）：{pitch}")
            }
            Self::MissingSecondaryPitch => write!(f, "双音交替震音必须提供第二音高"),
            Self::IdenticalTwoNotePitches { pitch } => {
                write!(f, "双音交替震音的两个音高不能相同：{pitch}")
            }
            Self::UnexpectedSecondaryNote => write!(f, "单音震音不应设置第二音符或第二音高"),
            Self::MismatchedTwoNoteDurations { primary, secondary } => {
                write!(
                    f,
                    "双音交替震音两侧书面时值必须一致：{} 与 {}",
                    primary.denominator(),
                    secondary.denominator()
                )
            }
            Self::EffectiveBeamCountExceeded {
                beam_count,
                slash_count,
                limit,
            } => write!(
                f,
                "震音有效符尾横杠总数超出上限：符尾横杠 {beam_count} + 斜杠 {slash_count} > {limit}"
            ),
            Self::SlashCountOutOfRange { slash_count } => {
                write!(f, "震音斜杠数量超出规范范围（1..=4）：{slash_count}")
            }
            Self::SubdivisionFinerThanNotated {
                written_denominator,
                subdivision_denominator,
            } => write!(
                f,
                "震音细分时值（1/{subdivision_denominator}）不得慢于或等于书面时值（1/{written_denominator}）"
            ),
            Self::TwoNoteGapTooNarrow {
                gap_milli,
                min_milli,
            } => write!(
                f,
                "双音震音符干水平间距过窄：{gap_milli} 毫谱距 < 最小要求 {min_milli} 毫谱距"
            ),
            Self::InvalidStemDirectionForBeamedNote => {
                write!(f, "带符尾横杠的震音音符必须指定向上或向下的符干方向")
            }
        }
    }
}

impl std::error::Error for TremoloSpecError {}

fn stack_height_milli(count: u8, thickness_milli: u32, gap_milli: u32) -> u32 {
    if count == 0 {
        return 0;
    }
    let count_u32 = u32::from(count);
    let gaps = count_u32.saturating_sub(1);
    count_u32
        .saturating_mul(thickness_milli)
        .saturating_add(gaps.saturating_mul(gap_milli))
}

fn validate_request(
    req: &TremoloRequest,
    rules: &TremoloClearanceRules,
) -> Result<(), TremoloSpecError> {
    if req.ppq == 0 {
        return Err(TremoloSpecError::InvalidPpq);
    }
    if req.tuplet_actual == 0 || req.tuplet_normal == 0 {
        return Err(TremoloSpecError::InvalidTupletRatio {
            actual: req.tuplet_actual,
            normal: req.tuplet_normal,
        });
    }
    if req.velocity == 0 || req.velocity > 127 {
        return Err(TremoloSpecError::InvalidVelocity {
            velocity: req.velocity,
        });
    }
    if req.primary_pitch > 127 {
        return Err(TremoloSpecError::InvalidPitch {
            pitch: req.primary_pitch,
        });
    }

    let slash_count = req.slash_spec.slash_count();
    if slash_count == 0 || slash_count > MAX_SLASH_COUNT {
        return Err(TremoloSpecError::SlashCountOutOfRange { slash_count });
    }

    let beam_count = req.primary_value.beam_count();
    if beam_count > 0 && req.stem_direction == StemDirection::None {
        return Err(TremoloSpecError::InvalidStemDirectionForBeamedNote);
    }

    match req.kind {
        TremoloKind::SingleNote => {
            if req.secondary_pitch.is_some() || req.secondary_value.is_some() {
                return Err(TremoloSpecError::UnexpectedSecondaryNote);
            }
            if !req.slash_spec.is_unmeasured() {
                let effective = beam_count.saturating_add(slash_count);
                if effective > MAX_EFFECTIVE_BEAMS {
                    return Err(TremoloSpecError::EffectiveBeamCountExceeded {
                        beam_count,
                        slash_count,
                        limit: MAX_EFFECTIVE_BEAMS,
                    });
                }
            }
        }
        TremoloKind::TwoNoteAlternating => {
            let sec_pitch = req
                .secondary_pitch
                .ok_or(TremoloSpecError::MissingSecondaryPitch)?;
            if sec_pitch > 127 {
                return Err(TremoloSpecError::InvalidPitch { pitch: sec_pitch });
            }
            if sec_pitch == req.primary_pitch {
                return Err(TremoloSpecError::IdenticalTwoNotePitches {
                    pitch: req.primary_pitch,
                });
            }
            if let Some(sec_val) = req.secondary_value
                && sec_val != req.primary_value
            {
                return Err(TremoloSpecError::MismatchedTwoNoteDurations {
                    primary: req.primary_value,
                    secondary: sec_val,
                });
            }
            if req.horizontal_stem_gap_milli < rules.two_note_min_gap_milli {
                return Err(TremoloSpecError::TwoNoteGapTooNarrow {
                    gap_milli: req.horizontal_stem_gap_milli,
                    min_milli: rules.two_note_min_gap_milli,
                });
            }
        }
    }

    if !req.slash_spec.is_unmeasured() {
        let written_denom = req.primary_value.denominator();
        let subdiv_denom = req.slash_spec.subdivision_denominator();
        if req.kind == TremoloKind::TwoNoteAlternating && subdiv_denom <= written_denom {
            return Err(TremoloSpecError::SubdivisionFinerThanNotated {
                written_denominator: written_denom,
                subdivision_denominator: subdiv_denom,
            });
        }
    }

    Ok(())
}

pub fn resolve_slash_placement(
    req: &TremoloRequest,
    rules: &TremoloClearanceRules,
) -> Result<TremoloSlashPlacement, TremoloSpecError> {
    validate_request(req, rules)?;

    let slash_count = req.slash_spec.slash_count();
    let beam_count = req.primary_value.beam_count();
    let effective_beam_count = match req.kind {
        TremoloKind::SingleNote => {
            if req.slash_spec.is_unmeasured() {
                slash_count.max(beam_count)
            } else {
                beam_count.saturating_add(slash_count)
            }
        }
        TremoloKind::TwoNoteAlternating => slash_count.max(beam_count),
    };

    let beam_stack =
        stack_height_milli(beam_count, rules.beam_thickness_milli, rules.beam_gap_milli);
    let slash_stack = stack_height_milli(
        slash_count,
        rules.slash_thickness_milli,
        rules.slash_gap_milli,
    );

    let required_stem_length_milli = if !req.primary_value.has_stem() {
        slash_stack
            .saturating_add(rules.notehead_clearance_milli)
            .saturating_add(rules.beam_clearance_milli)
    } else if req.kind == TremoloKind::SingleNote {
        let beam_zone = if beam_count > 0 {
            beam_stack.saturating_add(rules.beam_clearance_milli)
        } else {
            rules.beam_clearance_milli
        };
        rules
            .notehead_clearance_milli
            .saturating_add(slash_stack)
            .saturating_add(beam_zone)
    } else {
        rules
            .notehead_clearance_milli
            .saturating_add(slash_stack)
            .saturating_add(rules.beam_clearance_milli)
    };

    let stem_extension_milli = required_stem_length_milli.saturating_sub(req.stem_length_milli);
    let effective_stem_len = req.stem_length_milli.max(required_stem_length_milli);

    let mut slash_offsets_from_notehead_milli = Vec::with_capacity(usize::from(slash_count));
    let pitch_step = rules
        .slash_thickness_milli
        .saturating_add(rules.slash_gap_milli);
    let first_offset = if req.kind == TremoloKind::SingleNote && beam_count > 0 {
        let upper_limit = effective_stem_len
            .saturating_sub(beam_stack)
            .saturating_sub(rules.beam_clearance_milli);
        upper_limit.saturating_sub(slash_stack)
    } else {
        let free_space = effective_stem_len
            .saturating_sub(rules.notehead_clearance_milli)
            .saturating_sub(slash_stack);
        rules
            .notehead_clearance_milli
            .saturating_add(free_space / 2)
    };

    for idx in 0..u32::from(slash_count) {
        slash_offsets_from_notehead_milli
            .push(first_offset.saturating_add(idx.saturating_mul(pitch_step)));
    }

    let avoided_primary_beams = if beam_count == 0 || req.kind == TremoloKind::TwoNoteAlternating {
        true
    } else if let Some(last_offset) = slash_offsets_from_notehead_milli.last() {
        let slash_top = last_offset.saturating_add(rules.slash_thickness_milli);
        let beam_bottom = effective_stem_len.saturating_sub(beam_stack);
        slash_top <= beam_bottom
    } else {
        true
    };

    let horizontal_gap_sufficient = match req.kind {
        TremoloKind::SingleNote => true,
        TremoloKind::TwoNoteAlternating => {
            req.horizontal_stem_gap_milli >= rules.two_note_min_gap_milli
        }
    };

    Ok(TremoloSlashPlacement {
        kind: req.kind,
        slash_count,
        beam_count,
        effective_beam_count,
        beam_stack_height_milli: beam_stack,
        slash_stack_height_milli: slash_stack,
        slash_offsets_from_notehead_milli,
        required_stem_length_milli,
        stem_extension_milli,
        avoided_primary_beams,
        horizontal_gap_sufficient,
    })
}

fn scaled_duration_ticks(
    base_ticks: u32,
    tuplet_actual: u32,
    tuplet_normal: u32,
) -> Result<u32, TremoloSpecError> {
    let numer = u64::from(base_ticks)
        .checked_mul(u64::from(tuplet_normal))
        .ok_or(TremoloSpecError::DurationOverflow)?;
    let scaled = numer / u64::from(tuplet_actual);
    if scaled == 0 {
        return Err(TremoloSpecError::DurationOverflow);
    }
    u32::try_from(scaled).map_err(|_| TremoloSpecError::DurationOverflow)
}

pub fn build_playback_plan(
    req: &TremoloRequest,
    rules: &TremoloClearanceRules,
) -> Result<TremoloPlaybackPlan, TremoloSpecError> {
    validate_request(req, rules)?;

    let raw_total = req.primary_value.base_duration_ticks(req.ppq)?;
    let total_duration_ticks =
        scaled_duration_ticks(raw_total, req.tuplet_actual, req.tuplet_normal)?;

    let raw_step_denom = if req.slash_spec.is_unmeasured() {
        DEFAULT_UNMEASURED_SUBDIV_DENOM
    } else if req.kind == TremoloKind::SingleNote {
        let effective_beams = req
            .primary_value
            .beam_count()
            .saturating_add(req.slash_spec.slash_count());
        match effective_beams {
            1 => 8,
            2 => 16,
            3 => 32,
            _ => 64,
        }
    } else {
        req.slash_spec.subdivision_denominator()
    };

    let whole_ticks = req
        .ppq
        .checked_mul(4)
        .ok_or(TremoloSpecError::DurationOverflow)?;
    if whole_ticks < raw_step_denom {
        return Err(TremoloSpecError::DurationTooShort {
            denominator: raw_step_denom,
            ppq: req.ppq,
        });
    }
    let raw_step = whole_ticks / raw_step_denom;
    let step_ticks = scaled_duration_ticks(raw_step, req.tuplet_actual, req.tuplet_normal)?
        .min(total_duration_ticks);

    let mut events = Vec::new();
    let mut offset = 0u32;
    let mut index = 0usize;

    while offset < total_duration_ticks {
        let remaining = total_duration_ticks.saturating_sub(offset);
        let duration_tick = if remaining < step_ticks.saturating_mul(2) && remaining != step_ticks {
            remaining
        } else {
            step_ticks.min(remaining)
        };
        let pitch = match req.kind {
            TremoloKind::SingleNote => req.primary_pitch,
            TremoloKind::TwoNoteAlternating => {
                if index.is_multiple_of(2) {
                    req.primary_pitch
                } else {
                    req.secondary_pitch.unwrap_or(req.primary_pitch)
                }
            }
        };
        events.push(TremoloSubdivisionEvent {
            index,
            offset_tick: offset,
            duration_tick,
            pitch,
            velocity: req.velocity,
        });
        offset = offset.saturating_add(duration_tick);
        index = index.saturating_add(1);
    }

    Ok(TremoloPlaybackPlan {
        kind: req.kind,
        is_unmeasured: req.slash_spec.is_unmeasured(),
        total_duration_ticks,
        subdivision_step_ticks: step_ticks,
        events,
    })
}

pub fn resolve_tremolo_spec(
    req: &TremoloRequest,
    rules: &TremoloClearanceRules,
) -> Result<TremoloResolvedSpec, TremoloSpecError> {
    let placement = resolve_slash_placement(req, rules)?;
    let playback = build_playback_plan(req, rules)?;
    Ok(TremoloResolvedSpec {
        placement,
        playback,
    })
}

pub fn audit_tremolo_batch(
    items: &[TremoloMeasureItem],
    rules: &TremoloClearanceRules,
) -> TremoloBatchAudit {
    let mut resolved = Vec::new();
    let mut issues = Vec::new();
    let mut slash_count_distribution = BTreeMap::new();
    let mut affected_measures = BTreeSet::new();

    for item in items {
        match resolve_tremolo_spec(&item.request, rules) {
            Ok(spec) => {
                let entry = slash_count_distribution
                    .entry(spec.placement.slash_count)
                    .or_insert(0);
                *entry += 1;
                affected_measures.insert(item.measure_index);
                resolved.push((item.measure_index, item.beat_index, spec));
            }
            Err(error) => {
                affected_measures.insert(item.measure_index);
                issues.push(TremoloAuditIssue {
                    measure_index: item.measure_index,
                    beat_index: item.beat_index,
                    error,
                });
            }
        }
    }

    TremoloBatchAudit {
        resolved,
        issues,
        slash_count_distribution,
        affected_measures,
    }
}

#[cfg(test)]
mod tests;
