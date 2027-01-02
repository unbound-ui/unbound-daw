use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MAX_PPQ: u64 = 9600;
const MIN_SWING_RATIO_BPS: u32 = 5000;
const MAX_SWING_RATIO_BPS: u32 = 7500;
const BPS_SCALE: u128 = 10_000;
const TRIPLET_NUM: u128 = 2;
const TRIPLET_DEN: u128 = 3;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VELOCITY: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwingGridDivision {
    Quarter,
    Eighth,
    Sixteenth,
}

impl SwingGridDivision {
    pub fn step_ticks(self, ppq: u64) -> Option<u64> {
        let divisor = match self {
            Self::Quarter => 1_u64,
            Self::Eighth => 2_u64,
            Self::Sixteenth => 4_u64,
        };
        if ppq == 0 || !ppq.is_multiple_of(divisor) {
            return None;
        }
        Some(ppq / divisor)
    }

    pub fn pair_ticks(self, ppq: u64) -> Option<u64> {
        self.step_ticks(ppq)?.checked_mul(2)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapClipPolicy {
    TruncatePrevious,
    PreserveMinimumDuration,
    RejectOverlap,
    MergeSamePitch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwingSpecConfig {
    pub ppq: u64,
    pub division: SwingGridDivision,
    pub swing_ratio_bps: u32,
    pub triplet_tolerance_ticks: u64,
    pub min_note_duration_ticks: u64,
    pub overlap_policy: OverlapClipPolicy,
    pub max_shift_ticks: u64,
}

impl Default for SwingSpecConfig {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            division: SwingGridDivision::Eighth,
            swing_ratio_bps: 6000,
            triplet_tolerance_ticks: 8,
            min_note_duration_ticks: 1,
            overlap_policy: OverlapClipPolicy::TruncatePrevious,
            max_shift_ticks: DEFAULT_PPQ / 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwingNote {
    pub id: u64,
    pub pitch: u8,
    pub channel: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShiftedSwingNote {
    pub id: u64,
    pub pitch: u8,
    pub channel: u8,
    pub original_start_tick: u64,
    pub shifted_start_tick: u64,
    pub original_duration_ticks: u64,
    pub effective_duration_ticks: u64,
    pub shift_delta_ticks: i64,
    pub is_offbeat: bool,
    pub clipped_by_ticks: u64,
    pub merged_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TripletMappingReport {
    pub division: SwingGridDivision,
    pub ppq: u64,
    pub straight_offbeat_tick: u64,
    pub triplet_offbeat_tick: u64,
    pub swung_offbeat_tick: u64,
    pub shift_from_straight_ticks: i64,
    pub distance_to_triplet_ticks: u64,
    pub is_exact_triplet_feel: bool,
    pub triplet_blend_bps: u32,
    pub exceeds_triplet_feel: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwingValidationSummary {
    pub total_notes: usize,
    pub shifted_offbeat_count: usize,
    pub clipped_note_count: usize,
    pub merged_note_count: usize,
    pub max_applied_shift_ticks: u64,
    pub triplet_mapping: TripletMappingReport,
    pub notes_by_pitch: BTreeMap<u8, usize>,
    pub affected_channels: BTreeSet<u8>,
    pub notes: Vec<ShiftedSwingNote>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwingSpecError {
    InvalidPpq {
        ppq: u64,
    },
    InvalidDivisionStep {
        ppq: u64,
        division: SwingGridDivision,
    },
    SwingRatioOutOfRange {
        ratio_bps: u32,
        min_bps: u32,
        max_bps: u32,
    },
    InvalidMaxShift {
        max_shift_ticks: u64,
        limit_ticks: u64,
    },
    InvalidTripletTolerance {
        tolerance_ticks: u64,
        limit_ticks: u64,
    },
    InvalidMinDuration {
        min_duration_ticks: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    InvalidPitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidChannel {
        note_id: u64,
        channel: u8,
    },
    InvalidVelocity {
        note_id: u64,
        velocity: u8,
    },
    ZeroNoteDuration {
        note_id: u64,
    },
    NoteOverlapConflict {
        first_id: u64,
        second_id: u64,
        pitch: u8,
        channel: u8,
        overlap_ticks: u64,
    },
    MinDurationViolation {
        note_id: u64,
        required_ticks: u64,
        available_ticks: u64,
    },
    TickOverflow {
        note_id: u64,
    },
}

impl fmt::Display for SwingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { ppq } => {
                write!(f, "无效的 PPQ 基准值：{ppq}（允许范围 1..={MAX_PPQ}）")
            }
            Self::InvalidDivisionStep { ppq, division } => {
                write!(f, "PPQ={ppq} 无法整除{}摇摆步进", division.label_zh())
            }
            Self::SwingRatioOutOfRange {
                ratio_bps,
                min_bps,
                max_bps,
            } => {
                write!(
                    f,
                    "摇摆比例超出范围：{ratio_bps} bps（允许范围 {min_bps}..={max_bps}）"
                )
            }
            Self::InvalidMaxShift {
                max_shift_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "最大反拍偏移上限无效：{max_shift_ticks} ticks（允许上限 {limit_ticks} ticks）"
                )
            }
            Self::InvalidTripletTolerance {
                tolerance_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "三连音容差无效：{tolerance_ticks} ticks（允许上限 {limit_ticks} ticks）"
                )
            }
            Self::InvalidMinDuration { min_duration_ticks } => {
                write!(f, "最小时值必须大于 0，当前为 {min_duration_ticks} ticks")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复音符编号：{note_id}")
            }
            Self::InvalidPitch { note_id, pitch } => {
                write!(f, "音符 {note_id} 音高超出范围：{pitch}（允许 0..=127）")
            }
            Self::InvalidChannel { note_id, channel } => {
                write!(f, "音符 {note_id} 通道超出范围：{channel}（允许 0..=15）")
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(f, "音符 {note_id} 力度超出范围：{velocity}（允许 1..=127）")
            }
            Self::ZeroNoteDuration { note_id } => {
                write!(f, "音符 {note_id} 时值必须大于 0")
            }
            Self::NoteOverlapConflict {
                first_id,
                second_id,
                pitch,
                channel,
                overlap_ticks,
            } => {
                write!(
                    f,
                    "音符 {first_id} 与 {second_id} 在通道 {channel} 音高 {pitch} 发生重叠（{overlap_ticks} ticks）"
                )
            }
            Self::MinDurationViolation {
                note_id,
                required_ticks,
                available_ticks,
            } => {
                write!(
                    f,
                    "音符 {note_id} 裁剪后时值不足：需要至少 {required_ticks} ticks，实际仅剩 {available_ticks} ticks"
                )
            }
            Self::TickOverflow { note_id } => {
                write!(f, "音符 {note_id} 时间戳计算发生整数溢出")
            }
        }
    }
}

impl Error for SwingSpecError {}

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

pub fn div_round_u128(numerator: u128, denominator: u128) -> u64 {
    if denominator == 0 {
        return 0;
    }
    let rounded = (numerator + denominator / 2) / denominator;
    u64::try_from(rounded).unwrap_or(u64::MAX)
}

pub fn legacy_ppq_to_standard_tick(raw_tick: u64, source_ppq: u64) -> Result<u64, SwingSpecError> {
    if source_ppq == 0 || source_ppq > MAX_PPQ {
        return Err(SwingSpecError::InvalidPpq { ppq: source_ppq });
    }
    let numerator = u128::from(raw_tick) * u128::from(DEFAULT_PPQ);
    let rounded = (numerator + u128::from(source_ppq) / 2) / u128::from(source_ppq);
    u64::try_from(rounded).map_err(|_| SwingSpecError::TickOverflow { note_id: 0 })
}

pub fn normalize_swing_ratio_from_triplet_blend(triplet_blend_bps: u32) -> u32 {
    let clamped = triplet_blend_bps.min(10_000);
    let span_num = BPS_SCALE * TRIPLET_NUM - u128::from(MIN_SWING_RATIO_BPS) * TRIPLET_DEN;
    let delta = (span_num * u128::from(clamped) + (BPS_SCALE * TRIPLET_DEN) / 2)
        / (BPS_SCALE * TRIPLET_DEN);
    let result = u128::from(MIN_SWING_RATIO_BPS) + delta;
    u32::try_from(result)
        .unwrap_or(MAX_SWING_RATIO_BPS)
        .clamp(MIN_SWING_RATIO_BPS, MAX_SWING_RATIO_BPS)
}

pub fn validate_config(config: &SwingSpecConfig) -> Result<(), SwingSpecError> {
    if config.ppq == 0 || config.ppq > MAX_PPQ {
        return Err(SwingSpecError::InvalidPpq { ppq: config.ppq });
    }
    let pair_ticks =
        config
            .division
            .pair_ticks(config.ppq)
            .ok_or(SwingSpecError::InvalidDivisionStep {
                ppq: config.ppq,
                division: config.division,
            })?;
    if config.swing_ratio_bps < MIN_SWING_RATIO_BPS || config.swing_ratio_bps > MAX_SWING_RATIO_BPS
    {
        return Err(SwingSpecError::SwingRatioOutOfRange {
            ratio_bps: config.swing_ratio_bps,
            min_bps: MIN_SWING_RATIO_BPS,
            max_bps: MAX_SWING_RATIO_BPS,
        });
    }
    let shift_limit = pair_ticks / 2;
    if config.max_shift_ticks > shift_limit {
        return Err(SwingSpecError::InvalidMaxShift {
            max_shift_ticks: config.max_shift_ticks,
            limit_ticks: shift_limit,
        });
    }
    let tol_limit = pair_ticks / 4;
    if config.triplet_tolerance_ticks > tol_limit {
        return Err(SwingSpecError::InvalidTripletTolerance {
            tolerance_ticks: config.triplet_tolerance_ticks,
            limit_ticks: tol_limit,
        });
    }
    if config.min_note_duration_ticks == 0 {
        return Err(SwingSpecError::InvalidMinDuration {
            min_duration_ticks: config.min_note_duration_ticks,
        });
    }
    Ok(())
}

pub fn compute_triplet_mapping(
    config: &SwingSpecConfig,
) -> Result<TripletMappingReport, SwingSpecError> {
    validate_config(config)?;
    let pair_ticks =
        config
            .division
            .pair_ticks(config.ppq)
            .ok_or(SwingSpecError::InvalidDivisionStep {
                ppq: config.ppq,
                division: config.division,
            })?;
    let straight_offbeat_tick = pair_ticks / 2;
    let triplet_offbeat_tick = div_round_u128(u128::from(pair_ticks) * TRIPLET_NUM, TRIPLET_DEN);
    let raw_swung = div_round_u128(
        u128::from(pair_ticks) * u128::from(config.swing_ratio_bps),
        BPS_SCALE,
    );
    let raw_shift = raw_swung.saturating_sub(straight_offbeat_tick);
    let capped_shift = raw_shift.min(config.max_shift_ticks);
    let swung_offbeat_tick = straight_offbeat_tick.saturating_add(capped_shift);
    let shift_from_straight_ticks = i64::try_from(capped_shift).unwrap_or(i64::MAX);
    let distance_to_triplet_ticks = swung_offbeat_tick.abs_diff(triplet_offbeat_tick);
    let is_exact_triplet_feel = distance_to_triplet_ticks <= config.triplet_tolerance_ticks;
    let exceeds_triplet_feel = swung_offbeat_tick > triplet_offbeat_tick;
    let triplet_span = triplet_offbeat_tick.saturating_sub(straight_offbeat_tick);
    let triplet_blend_bps = if triplet_span == 0 {
        0
    } else if swung_offbeat_tick >= triplet_offbeat_tick {
        10_000
    } else {
        let blend = div_round_u128(
            u128::from(capped_shift) * BPS_SCALE,
            u128::from(triplet_span),
        );
        u32::try_from(blend).unwrap_or(10_000).min(10_000)
    };
    Ok(TripletMappingReport {
        division: config.division,
        ppq: config.ppq,
        straight_offbeat_tick,
        triplet_offbeat_tick,
        swung_offbeat_tick,
        shift_from_straight_ticks,
        distance_to_triplet_ticks,
        is_exact_triplet_feel,
        triplet_blend_bps,
        exceeds_triplet_feel,
    })
}

pub fn compute_offbeat_shift_ticks(config: &SwingSpecConfig) -> Result<u64, SwingSpecError> {
    let report = compute_triplet_mapping(config)?;
    Ok(report
        .swung_offbeat_tick
        .saturating_sub(report.straight_offbeat_tick))
}

pub fn is_offbeat_position(
    start_tick: u64,
    pair_ticks: u64,
    step_ticks: u64,
    tolerance_ticks: u64,
) -> bool {
    if pair_ticks == 0 || step_ticks == 0 {
        return false;
    }
    let phase = start_tick % pair_ticks;
    phase.abs_diff(step_ticks) <= tolerance_ticks
}

fn validate_notes(notes: &[SwingNote]) -> Result<(), SwingSpecError> {
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if !seen_ids.insert(note.id) {
            return Err(SwingSpecError::DuplicateNoteId { note_id: note.id });
        }
        if note.pitch > MAX_MIDI_PITCH {
            return Err(SwingSpecError::InvalidPitch {
                note_id: note.id,
                pitch: note.pitch,
            });
        }
        if note.channel > MAX_MIDI_CHANNEL {
            return Err(SwingSpecError::InvalidChannel {
                note_id: note.id,
                channel: note.channel,
            });
        }
        if note.velocity == 0 || note.velocity > MAX_MIDI_VELOCITY {
            return Err(SwingSpecError::InvalidVelocity {
                note_id: note.id,
                velocity: note.velocity,
            });
        }
        if note.duration_ticks == 0 {
            return Err(SwingSpecError::ZeroNoteDuration { note_id: note.id });
        }
    }
    Ok(())
}

pub fn apply_swing_and_validate(
    config: &SwingSpecConfig,
    notes: &[SwingNote],
) -> Result<SwingValidationSummary, SwingSpecError> {
    let triplet_mapping = compute_triplet_mapping(config)?;
    validate_notes(notes)?;

    let step_ticks =
        config
            .division
            .step_ticks(config.ppq)
            .ok_or(SwingSpecError::InvalidDivisionStep {
                ppq: config.ppq,
                division: config.division,
            })?;
    let pair_ticks =
        config
            .division
            .pair_ticks(config.ppq)
            .ok_or(SwingSpecError::InvalidDivisionStep {
                ppq: config.ppq,
                division: config.division,
            })?;
    let shift_ticks = triplet_mapping
        .swung_offbeat_tick
        .saturating_sub(triplet_mapping.straight_offbeat_tick);

    let mut shifted_by_lane: BTreeMap<(u8, u8), Vec<ShiftedSwingNote>> = BTreeMap::new();
    let mut shifted_offbeat_count = 0_usize;
    let mut max_applied_shift_ticks = 0_u64;

    for note in notes {
        let is_offbeat = is_offbeat_position(
            note.start_tick,
            pair_ticks,
            step_ticks,
            config.triplet_tolerance_ticks,
        );
        let applied_shift = if is_offbeat { shift_ticks } else { 0 };
        let shifted_start_tick = note
            .start_tick
            .checked_add(applied_shift)
            .ok_or(SwingSpecError::TickOverflow { note_id: note.id })?;
        shifted_start_tick
            .checked_add(note.duration_ticks)
            .ok_or(SwingSpecError::TickOverflow { note_id: note.id })?;
        if applied_shift > 0 {
            shifted_offbeat_count += 1;
            if applied_shift > max_applied_shift_ticks {
                max_applied_shift_ticks = applied_shift;
            }
        }
        let shifted = ShiftedSwingNote {
            id: note.id,
            pitch: note.pitch,
            channel: note.channel,
            original_start_tick: note.start_tick,
            shifted_start_tick,
            original_duration_ticks: note.duration_ticks,
            effective_duration_ticks: note.duration_ticks,
            shift_delta_ticks: i64::try_from(applied_shift).unwrap_or(i64::MAX),
            is_offbeat,
            clipped_by_ticks: 0,
            merged_count: 0,
        };
        shifted_by_lane
            .entry((note.channel, note.pitch))
            .or_default()
            .push(shifted);
    }

    let mut output_notes = Vec::with_capacity(notes.len());
    let mut clipped_note_count = 0_usize;
    let mut merged_note_count = 0_usize;
    let mut notes_by_pitch: BTreeMap<u8, usize> = BTreeMap::new();
    let mut affected_channels: BTreeSet<u8> = BTreeSet::new();

    for ((channel, pitch), mut lane) in shifted_by_lane {
        lane.sort_by_key(|item| (item.shifted_start_tick, item.id));
        let mut resolved: Vec<ShiftedSwingNote> = Vec::with_capacity(lane.len());
        for next in lane {
            if let Some(prev) = resolved.last_mut() {
                let prev_end = prev
                    .shifted_start_tick
                    .checked_add(prev.effective_duration_ticks)
                    .ok_or(SwingSpecError::TickOverflow { note_id: prev.id })?;
                if prev_end > next.shifted_start_tick {
                    let overlap_ticks = prev_end - next.shifted_start_tick;
                    match config.overlap_policy {
                        OverlapClipPolicy::RejectOverlap => {
                            return Err(SwingSpecError::NoteOverlapConflict {
                                first_id: prev.id,
                                second_id: next.id,
                                pitch,
                                channel,
                                overlap_ticks,
                            });
                        }
                        OverlapClipPolicy::PreserveMinimumDuration => {
                            let available_ticks = next
                                .shifted_start_tick
                                .saturating_sub(prev.shifted_start_tick);
                            if available_ticks < config.min_note_duration_ticks {
                                return Err(SwingSpecError::MinDurationViolation {
                                    note_id: prev.id,
                                    required_ticks: config.min_note_duration_ticks,
                                    available_ticks,
                                });
                            }
                            prev.effective_duration_ticks = available_ticks;
                            prev.clipped_by_ticks =
                                prev.clipped_by_ticks.saturating_add(overlap_ticks);
                            clipped_note_count += 1;
                            resolved.push(next);
                        }
                        OverlapClipPolicy::TruncatePrevious => {
                            let available_ticks = next
                                .shifted_start_tick
                                .saturating_sub(prev.shifted_start_tick)
                                .max(config.min_note_duration_ticks);
                            let reduced = prev
                                .effective_duration_ticks
                                .saturating_sub(available_ticks);
                            prev.effective_duration_ticks = available_ticks;
                            if reduced > 0 {
                                prev.clipped_by_ticks =
                                    prev.clipped_by_ticks.saturating_add(reduced);
                                clipped_note_count += 1;
                            }
                            resolved.push(next);
                        }
                        OverlapClipPolicy::MergeSamePitch => {
                            let next_end = next
                                .shifted_start_tick
                                .checked_add(next.effective_duration_ticks)
                                .ok_or(SwingSpecError::TickOverflow { note_id: next.id })?;
                            let merged_end = prev_end.max(next_end);
                            prev.effective_duration_ticks =
                                merged_end.saturating_sub(prev.shifted_start_tick);
                            prev.merged_count = prev.merged_count.saturating_add(1);
                            merged_note_count += 1;
                        }
                    }
                    continue;
                }
            }
            resolved.push(next);
        }

        for item in resolved {
            *notes_by_pitch.entry(pitch).or_insert(0) += 1;
            affected_channels.insert(channel);
            output_notes.push(item);
        }
    }

    output_notes.sort_by_key(|item| (item.shifted_start_tick, item.channel, item.pitch, item.id));

    Ok(SwingValidationSummary {
        total_notes: output_notes.len(),
        shifted_offbeat_count,
        clipped_note_count,
        merged_note_count,
        max_applied_shift_ticks,
        triplet_mapping,
        notes_by_pitch,
        affected_channels,
        notes: output_notes,
    })
}

#[cfg(test)]
mod tests;
