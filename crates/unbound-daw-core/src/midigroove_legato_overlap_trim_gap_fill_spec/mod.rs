use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const MAX_PPQ: u32 = 9_600;
const MIN_DURATION_LIMIT: u64 = 1;
const MAX_GAP_THRESHOLD_TICKS: u64 = 960 * 16;
const MAX_NOTES: usize = 16_384;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LegatoScope {
    PerPitch,
    PerChannel,
    PerChannelPitch,
    Monophonic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScopeKey {
    All,
    Channel(u8),
    Pitch(u8),
    ChannelPitch { channel: u8, pitch: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    TrimEarlier,
    TrimEarlierKeepMinDuration,
    PreserveOverlap,
    RemoveContained,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapFillPolicy {
    Off,
    ExtendToNext,
    ExtendToNextBounded { max_extension_ticks: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryPolicy {
    PreserveLastNote,
    TrimOrExtendToClipEnd { clip_end_tick: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
}

impl MidiNoteEvent {
    pub fn end_tick(&self) -> Result<u64, LegatoSpecError> {
        self.start_tick
            .checked_add(self.duration_ticks)
            .ok_or(LegatoSpecError::TickOverflow {
                note_id: self.id,
                start_tick: self.start_tick,
                duration_ticks: self.duration_ticks,
            })
    }

    pub fn validate(&self) -> Result<(), LegatoSpecError> {
        if self.channel > 15 {
            return Err(LegatoSpecError::InvalidChannel {
                note_id: self.id,
                channel: self.channel,
            });
        }
        if self.pitch > 127 {
            return Err(LegatoSpecError::InvalidPitch {
                note_id: self.id,
                pitch: self.pitch,
            });
        }
        if self.velocity == 0 || self.velocity > 127 {
            return Err(LegatoSpecError::InvalidVelocity {
                note_id: self.id,
                velocity: self.velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(LegatoSpecError::ZeroDuration { note_id: self.id });
        }
        let _ = self.end_tick()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoConfig {
    pub ppq: u32,
    pub scope: LegatoScope,
    pub overlap_policy: OverlapPolicy,
    pub gap_fill_policy: GapFillPolicy,
    pub boundary_policy: BoundaryPolicy,
    pub min_duration_ticks: u64,
    pub target_gap_ticks: u64,
    pub max_gap_ticks: u64,
    pub allow_velocity_tie_break: bool,
}

impl Default for LegatoConfig {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            scope: LegatoScope::PerChannelPitch,
            overlap_policy: OverlapPolicy::TrimEarlierKeepMinDuration,
            gap_fill_policy: GapFillPolicy::ExtendToNext,
            boundary_policy: BoundaryPolicy::PreserveLastNote,
            min_duration_ticks: MIN_DURATION_LIMIT,
            target_gap_ticks: 0,
            max_gap_ticks: u64::from(DEFAULT_PPQ) * 2,
            allow_velocity_tie_break: true,
        }
    }
}

impl LegatoConfig {
    pub fn validate(&self) -> Result<(), LegatoSpecError> {
        if self.ppq == 0 || self.ppq > MAX_PPQ {
            return Err(LegatoSpecError::InvalidPpq { actual: self.ppq });
        }
        if self.min_duration_ticks < MIN_DURATION_LIMIT {
            return Err(LegatoSpecError::InvalidMinDuration {
                min_duration_ticks: self.min_duration_ticks,
            });
        }
        if self.max_gap_ticks > MAX_GAP_THRESHOLD_TICKS {
            return Err(LegatoSpecError::GapThresholdOverflow {
                max_gap_ticks: self.max_gap_ticks,
                limit: MAX_GAP_THRESHOLD_TICKS,
            });
        }
        if self.target_gap_ticks > self.max_gap_ticks {
            return Err(LegatoSpecError::TargetGapExceedsMax {
                target_gap_ticks: self.target_gap_ticks,
                max_gap_ticks: self.max_gap_ticks,
            });
        }
        if let GapFillPolicy::ExtendToNextBounded {
            max_extension_ticks,
        } = self.gap_fill_policy
            && max_extension_ticks == 0
        {
            return Err(LegatoSpecError::InvalidExtensionBound {
                max_extension_ticks,
            });
        }
        if let BoundaryPolicy::TrimOrExtendToClipEnd { clip_end_tick } = self.boundary_policy
            && clip_end_tick == 0
        {
            return Err(LegatoSpecError::InvalidClipEnd { clip_end_tick });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteChangeKind {
    Unchanged,
    OverlapTrimmed,
    GapFilled,
    BoundaryAdjusted,
    RemovedContained,
    ClampedMinDuration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteChangeRecord {
    pub note_id: u64,
    pub kind: NoteChangeKind,
    pub original_start_tick: u64,
    pub original_duration_ticks: u64,
    pub new_start_tick: u64,
    pub new_duration_ticks: u64,
    pub delta_duration_ticks: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PairDiagnostic {
    pub scope_key: ScopeKey,
    pub earlier_id: u64,
    pub later_id: u64,
    pub overlap_ticks: u64,
    pub gap_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoReport {
    pub notes: Vec<MidiNoteEvent>,
    pub removed_note_ids: BTreeSet<u64>,
    pub changes: Vec<NoteChangeRecord>,
    pub trimmed_count: usize,
    pub gap_filled_count: usize,
    pub boundary_adjusted_count: usize,
    pub removed_count: usize,
    pub unchanged_count: usize,
    pub min_duration_clamped_count: usize,
    pub total_trimmed_ticks: u64,
    pub total_filled_ticks: u64,
    pub per_scope_note_counts: BTreeMap<ScopeKey, usize>,
}

impl LegatoReport {
    pub fn is_clean_legato(&self, config: &LegatoConfig) -> Result<bool, LegatoSpecError> {
        let diagnostics = detect_overlaps_and_gaps(&self.notes, config)?;
        for diag in diagnostics {
            if config.overlap_policy != OverlapPolicy::PreserveOverlap && diag.overlap_ticks > 0 {
                return Ok(false);
            }
            if config.gap_fill_policy == GapFillPolicy::ExtendToNext
                && diag.gap_ticks > config.target_gap_ticks
                && diag.gap_ticks <= config.max_gap_ticks
            {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LegatoSpecError {
    InvalidPpq {
        actual: u32,
    },
    InvalidChannel {
        note_id: u64,
        channel: u8,
    },
    InvalidPitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidVelocity {
        note_id: u64,
        velocity: u8,
    },
    ZeroDuration {
        note_id: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    TooManyNotes {
        count: usize,
        max: usize,
    },
    TickOverflow {
        note_id: u64,
        start_tick: u64,
        duration_ticks: u64,
    },
    InvalidMinDuration {
        min_duration_ticks: u64,
    },
    GapThresholdOverflow {
        max_gap_ticks: u64,
        limit: u64,
    },
    TargetGapExceedsMax {
        target_gap_ticks: u64,
        max_gap_ticks: u64,
    },
    InvalidExtensionBound {
        max_extension_ticks: u64,
    },
    InvalidClipEnd {
        clip_end_tick: u64,
    },
}

impl fmt::Display for LegatoSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(f, "非法 PPQ 时间基准：{actual}（允许范围 1..={MAX_PPQ}）")
            }
            Self::InvalidChannel { note_id, channel } => {
                write!(f, "音符 {note_id} 通道非法：{channel}（允许范围 0..=15）")
            }
            Self::InvalidPitch { note_id, pitch } => {
                write!(f, "音符 {note_id} 音高非法：{pitch}（允许范围 0..=127）")
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(f, "音符 {note_id} 力度非法：{velocity}（允许范围 1..=127）")
            }
            Self::ZeroDuration { note_id } => {
                write!(f, "音符 {note_id} 时值必须大于 0 tick")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "存在重复音符编号：{note_id}")
            }
            Self::TooManyNotes { count, max } => {
                write!(f, "音符数量超出上限：{count} > {max}")
            }
            Self::TickOverflow {
                note_id,
                start_tick,
                duration_ticks,
            } => {
                write!(
                    f,
                    "音符 {note_id} 结束时间溢出：起点 {start_tick} + 时值 {duration_ticks}"
                )
            }
            Self::InvalidMinDuration { min_duration_ticks } => {
                write!(
                    f,
                    "最小时值必须至少为 {MIN_DURATION_LIMIT} tick，当前为 {min_duration_ticks}"
                )
            }
            Self::GapThresholdOverflow {
                max_gap_ticks,
                limit,
            } => {
                write!(f, "间隙补齐阈值超出上限：{max_gap_ticks} > {limit}")
            }
            Self::TargetGapExceedsMax {
                target_gap_ticks,
                max_gap_ticks,
            } => {
                write!(
                    f,
                    "目标间隙 {target_gap_ticks} 不能大于最大间隙阈值 {max_gap_ticks}"
                )
            }
            Self::InvalidExtensionBound {
                max_extension_ticks,
            } => {
                write!(
                    f,
                    "有界延长上限必须大于 0 tick，当前为 {max_extension_ticks}"
                )
            }
            Self::InvalidClipEnd { clip_end_tick } => {
                write!(f, "片段结束位置必须大于 0 tick，当前为 {clip_end_tick}")
            }
        }
    }
}

impl Error for LegatoSpecError {}

pub fn normalize_tick_to_960(raw_tick: u64, source_ppq: u32) -> Result<u64, LegatoSpecError> {
    if source_ppq == 0 || source_ppq > MAX_PPQ {
        return Err(LegatoSpecError::InvalidPpq { actual: source_ppq });
    }
    if source_ppq == DEFAULT_PPQ {
        return Ok(raw_tick);
    }
    let numerator = u128::from(raw_tick) * u128::from(DEFAULT_PPQ);
    let denom = u128::from(source_ppq);
    let rounded = (numerator + denom / 2) / denom;
    u64::try_from(rounded).map_err(|_| LegatoSpecError::TickOverflow {
        note_id: 0,
        start_tick: raw_tick,
        duration_ticks: 0,
    })
}

fn scope_key_for(note: &MidiNoteEvent, scope: LegatoScope) -> ScopeKey {
    match scope {
        LegatoScope::Monophonic => ScopeKey::All,
        LegatoScope::PerChannel => ScopeKey::Channel(note.channel),
        LegatoScope::PerPitch => ScopeKey::Pitch(note.pitch),
        LegatoScope::PerChannelPitch => ScopeKey::ChannelPitch {
            channel: note.channel,
            pitch: note.pitch,
        },
    }
}

fn validate_notes(notes: &[MidiNoteEvent]) -> Result<(), LegatoSpecError> {
    if notes.len() > MAX_NOTES {
        return Err(LegatoSpecError::TooManyNotes {
            count: notes.len(),
            max: MAX_NOTES,
        });
    }
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        note.validate()?;
        if !seen_ids.insert(note.id) {
            return Err(LegatoSpecError::DuplicateNoteId { note_id: note.id });
        }
    }
    Ok(())
}

fn sort_scope_notes(notes: &mut [MidiNoteEvent], allow_velocity_tie_break: bool) {
    notes.sort_by(|a, b| {
        let by_start = a.start_tick.cmp(&b.start_tick);
        if by_start != std::cmp::Ordering::Equal {
            return by_start;
        }
        if allow_velocity_tie_break {
            let by_vel = a.velocity.cmp(&b.velocity);
            if by_vel != std::cmp::Ordering::Equal {
                return by_vel;
            }
        }
        a.id.cmp(&b.id)
    });
}

pub fn group_notes_by_scope(
    notes: &[MidiNoteEvent],
    scope: LegatoScope,
) -> Result<BTreeMap<ScopeKey, Vec<MidiNoteEvent>>, LegatoSpecError> {
    validate_notes(notes)?;
    let mut groups: BTreeMap<ScopeKey, Vec<MidiNoteEvent>> = BTreeMap::new();
    for note in notes {
        let key = scope_key_for(note, scope);
        groups.entry(key).or_default().push(*note);
    }
    for group in groups.values_mut() {
        sort_scope_notes(group, true);
    }
    Ok(groups)
}

fn duration_delta(original: u64, updated: u64) -> i64 {
    if updated >= original {
        i64::try_from(updated - original).unwrap_or(i64::MAX)
    } else {
        -i64::try_from(original - updated).unwrap_or(i64::MAX)
    }
}

pub fn detect_overlaps_and_gaps(
    notes: &[MidiNoteEvent],
    config: &LegatoConfig,
) -> Result<Vec<PairDiagnostic>, LegatoSpecError> {
    config.validate()?;
    let mut groups = group_notes_by_scope(notes, config.scope)?;
    let mut diagnostics = Vec::new();
    for (scope_key, group) in &mut groups {
        sort_scope_notes(group, config.allow_velocity_tie_break);
        for pair in group.windows(2) {
            let earlier = pair[0];
            let later = pair[1];
            let earlier_end = earlier.end_tick()?;
            let overlap_ticks = earlier_end.saturating_sub(later.start_tick);
            let gap_ticks = later.start_tick.saturating_sub(earlier_end);
            diagnostics.push(PairDiagnostic {
                scope_key: *scope_key,
                earlier_id: earlier.id,
                later_id: later.id,
                overlap_ticks,
                gap_ticks,
            });
        }
    }
    Ok(diagnostics)
}

pub fn verify_monophonic_non_overlapping(
    notes: &[MidiNoteEvent],
    scope: LegatoScope,
    min_gap_ticks: u64,
) -> Result<bool, LegatoSpecError> {
    let groups = group_notes_by_scope(notes, scope)?;
    for group in groups.values() {
        for pair in group.windows(2) {
            let earlier_end = pair[0].end_tick()?;
            let required_next = earlier_end.saturating_add(min_gap_ticks);
            if pair[1].start_tick < required_next {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

pub fn apply_legato(
    notes: &[MidiNoteEvent],
    config: &LegatoConfig,
) -> Result<LegatoReport, LegatoSpecError> {
    config.validate()?;
    validate_notes(notes)?;

    let mut groups: BTreeMap<ScopeKey, Vec<MidiNoteEvent>> = BTreeMap::new();
    for note in notes {
        let key = scope_key_for(note, config.scope);
        groups.entry(key).or_default().push(*note);
    }

    let mut output_notes = Vec::with_capacity(notes.len());
    let mut removed_note_ids = BTreeSet::new();
    let mut changes = Vec::with_capacity(notes.len());
    let mut per_scope_note_counts = BTreeMap::new();

    let mut trimmed_count: usize = 0;
    let mut gap_filled_count: usize = 0;
    let mut boundary_adjusted_count: usize = 0;
    let mut removed_count: usize = 0;
    let mut unchanged_count: usize = 0;
    let mut min_duration_clamped_count: usize = 0;
    let mut total_trimmed_ticks: u64 = 0;
    let mut total_filled_ticks: u64 = 0;

    for (scope_key, mut group) in groups {
        sort_scope_notes(&mut group, config.allow_velocity_tie_break);

        if config.overlap_policy == OverlapPolicy::RemoveContained {
            let mut active: Vec<MidiNoteEvent> = Vec::with_capacity(group.len());
            for note in group {
                let note_end = note.end_tick()?;
                let contained = match active.last() {
                    Some(prev) => note_end <= prev.end_tick()?,
                    None => false,
                };
                if contained {
                    removed_note_ids.insert(note.id);
                    removed_count += 1;
                    changes.push(NoteChangeRecord {
                        note_id: note.id,
                        kind: NoteChangeKind::RemovedContained,
                        original_start_tick: note.start_tick,
                        original_duration_ticks: note.duration_ticks,
                        new_start_tick: note.start_tick,
                        new_duration_ticks: 0,
                        delta_duration_ticks: duration_delta(note.duration_ticks, 0),
                    });
                } else {
                    active.push(note);
                }
            }
            group = active;
        }

        let len = group.len();
        for idx in 0..len {
            let original = group[idx];
            let mut updated = original;
            let mut kind = NoteChangeKind::Unchanged;

            if idx + 1 < len {
                let next_start = group[idx + 1].start_tick;
                let target_end = next_start.saturating_sub(config.target_gap_ticks);
                let current_end = original.end_tick()?;

                if current_end > target_end {
                    match config.overlap_policy {
                        OverlapPolicy::PreserveOverlap => {}
                        OverlapPolicy::TrimEarlier | OverlapPolicy::RemoveContained => {
                            let raw_dur = target_end.saturating_sub(original.start_tick);
                            let new_dur = raw_dur.max(MIN_DURATION_LIMIT);
                            if new_dur < original.duration_ticks {
                                updated.duration_ticks = new_dur;
                                kind = if new_dur > raw_dur {
                                    NoteChangeKind::ClampedMinDuration
                                } else {
                                    NoteChangeKind::OverlapTrimmed
                                };
                            }
                        }
                        OverlapPolicy::TrimEarlierKeepMinDuration => {
                            let raw_dur = target_end.saturating_sub(original.start_tick);
                            let new_dur = raw_dur.max(config.min_duration_ticks);
                            if new_dur < original.duration_ticks {
                                updated.duration_ticks = new_dur;
                                kind = if new_dur > raw_dur {
                                    NoteChangeKind::ClampedMinDuration
                                } else {
                                    NoteChangeKind::OverlapTrimmed
                                };
                            }
                        }
                    }
                } else if current_end < target_end {
                    let gap_between_notes = next_start.saturating_sub(current_end);
                    if gap_between_notes <= config.max_gap_ticks {
                        let desired_extension = target_end.saturating_sub(current_end);
                        let extension = match config.gap_fill_policy {
                            GapFillPolicy::Off => 0,
                            GapFillPolicy::ExtendToNext => desired_extension,
                            GapFillPolicy::ExtendToNextBounded {
                                max_extension_ticks,
                            } => desired_extension.min(max_extension_ticks),
                        };
                        if extension > 0 {
                            updated.duration_ticks =
                                original.duration_ticks.saturating_add(extension);
                            kind = NoteChangeKind::GapFilled;
                        }
                    }
                }
            } else if let BoundaryPolicy::TrimOrExtendToClipEnd { clip_end_tick } =
                config.boundary_policy
            {
                let current_end = original.end_tick()?;
                if clip_end_tick > original.start_tick {
                    if current_end > clip_end_tick {
                        let new_dur =
                            (clip_end_tick - original.start_tick).max(config.min_duration_ticks);
                        if new_dur != original.duration_ticks {
                            updated.duration_ticks = new_dur;
                            kind = NoteChangeKind::BoundaryAdjusted;
                        }
                    } else if current_end < clip_end_tick {
                        let gap = clip_end_tick - current_end;
                        if gap <= config.max_gap_ticks {
                            let extension = match config.gap_fill_policy {
                                GapFillPolicy::Off => 0,
                                GapFillPolicy::ExtendToNext => gap,
                                GapFillPolicy::ExtendToNextBounded {
                                    max_extension_ticks,
                                } => gap.min(max_extension_ticks),
                            };
                            if extension > 0 {
                                updated.duration_ticks =
                                    original.duration_ticks.saturating_add(extension);
                                kind = NoteChangeKind::BoundaryAdjusted;
                            }
                        }
                    }
                }
            }

            match kind {
                NoteChangeKind::Unchanged => unchanged_count += 1,
                NoteChangeKind::OverlapTrimmed => {
                    trimmed_count += 1;
                    total_trimmed_ticks = total_trimmed_ticks.saturating_add(
                        original
                            .duration_ticks
                            .saturating_sub(updated.duration_ticks),
                    );
                }
                NoteChangeKind::ClampedMinDuration => {
                    trimmed_count += 1;
                    min_duration_clamped_count += 1;
                    total_trimmed_ticks = total_trimmed_ticks.saturating_add(
                        original
                            .duration_ticks
                            .saturating_sub(updated.duration_ticks),
                    );
                }
                NoteChangeKind::GapFilled => {
                    gap_filled_count += 1;
                    total_filled_ticks = total_filled_ticks.saturating_add(
                        updated
                            .duration_ticks
                            .saturating_sub(original.duration_ticks),
                    );
                }
                NoteChangeKind::BoundaryAdjusted => {
                    boundary_adjusted_count += 1;
                    if updated.duration_ticks > original.duration_ticks {
                        total_filled_ticks = total_filled_ticks
                            .saturating_add(updated.duration_ticks - original.duration_ticks);
                    } else {
                        total_trimmed_ticks = total_trimmed_ticks
                            .saturating_add(original.duration_ticks - updated.duration_ticks);
                    }
                }
                NoteChangeKind::RemovedContained => {}
            }

            changes.push(NoteChangeRecord {
                note_id: updated.id,
                kind,
                original_start_tick: original.start_tick,
                original_duration_ticks: original.duration_ticks,
                new_start_tick: updated.start_tick,
                new_duration_ticks: updated.duration_ticks,
                delta_duration_ticks: duration_delta(
                    original.duration_ticks,
                    updated.duration_ticks,
                ),
            });
            output_notes.push(updated);
        }

        per_scope_note_counts.insert(scope_key, len);
    }

    output_notes.sort_by_key(|note| (note.start_tick, note.channel, note.pitch, note.id));
    changes.sort_by_key(|rec| (rec.original_start_tick, rec.note_id));

    Ok(LegatoReport {
        notes: output_notes,
        removed_note_ids,
        changes,
        trimmed_count,
        gap_filled_count,
        boundary_adjusted_count,
        removed_count,
        unchanged_count,
        min_duration_clamped_count,
        total_trimmed_ticks,
        total_filled_ticks,
        per_scope_note_counts,
    })
}

#[cfg(test)]
mod tests;
