use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_PITCH: u8 = 127;
const MAX_MIDI_VELOCITY: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiNote {
    pub id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub release_velocity: u8,
}

impl MidiNote {
    pub fn end_tick(&self) -> Option<u64> {
        self.start_tick.checked_add(self.duration_ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegatoMode {
    PreserveExisting,
    StrictTrim,
    OverlapTrimOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapScope {
    SamePitchPerChannel,
    MonophonicPerChannel,
    GlobalSamePitch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegatoPolicy {
    pub mode: LegatoMode,
    pub scope: OverlapScope,
    pub legato_gap_ticks: u64,
    pub min_duration_ticks: u64,
    pub max_extension_ticks: Option<u64>,
    pub drop_swallowed_notes: bool,
    pub dedupe_identical_starts: bool,
    pub channel_filter: Option<BTreeSet<u8>>,
}

impl Default for LegatoPolicy {
    fn default() -> Self {
        Self {
            mode: LegatoMode::StrictTrim,
            scope: OverlapScope::SamePitchPerChannel,
            legato_gap_ticks: 1,
            min_duration_ticks: 1,
            max_extension_ticks: None,
            drop_swallowed_notes: true,
            dedupe_identical_starts: true,
            channel_filter: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceGuardError {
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
    InvalidReleaseVelocity {
        note_id: u64,
        release_velocity: u8,
    },
    ZeroDuration {
        note_id: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    TickOverflow {
        note_id: u64,
        start_tick: u64,
        duration_ticks: u64,
    },
    InvalidMinDuration {
        min_duration_ticks: u64,
    },
    InvalidFilterChannel {
        channel: u8,
    },
    MaxExtensionZero,
}

impl fmt::Display for VoiceGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { note_id, channel } => {
                write!(
                    f,
                    "音符 {note_id} 的通道号无效：{channel}，允许范围为 0..=15"
                )
            }
            Self::InvalidPitch { note_id, pitch } => {
                write!(f, "音符 {note_id} 的音高无效：{pitch}，允许范围为 0..=127")
            }
            Self::InvalidVelocity { note_id, velocity } => {
                write!(
                    f,
                    "音符 {note_id} 的力度无效：{velocity}，允许范围为 1..=127"
                )
            }
            Self::InvalidReleaseVelocity {
                note_id,
                release_velocity,
            } => {
                write!(
                    f,
                    "音符 {note_id} 的释音力度无效：{release_velocity}，允许范围为 0..=127"
                )
            }
            Self::ZeroDuration { note_id } => {
                write!(f, "音符 {note_id} 的时值不能为零")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符编号：{note_id}")
            }
            Self::TickOverflow {
                note_id,
                start_tick,
                duration_ticks,
            } => {
                write!(
                    f,
                    "音符 {note_id} 的结束时刻溢出：起始 {start_tick}，时值 {duration_ticks}"
                )
            }
            Self::InvalidMinDuration { min_duration_ticks } => {
                write!(f, "最小时值配置无效：{min_duration_ticks}，必须大于等于 1")
            }
            Self::InvalidFilterChannel { channel } => {
                write!(f, "通道筛选配置无效：{channel}，允许范围为 0..=15")
            }
            Self::MaxExtensionZero => {
                write!(f, "最大连奏延伸长度不能为零")
            }
        }
    }
}

impl Error for VoiceGuardError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimActionKind {
    Extended,
    TrimmedOverlap,
    ClampedToMinDuration,
    DroppedSwallowed,
    DroppedDuplicateStart,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrimAuditEntry {
    pub note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub kind: TrimActionKind,
    pub original_start: u64,
    pub original_duration: u64,
    pub new_duration: Option<u64>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapConflict {
    pub first_note_id: u64,
    pub second_note_id: u64,
    pub channel: u8,
    pub pitch: u8,
    pub overlap_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceGuardReport {
    pub notes: Vec<MidiNote>,
    pub audit: Vec<TrimAuditEntry>,
    pub extended_count: usize,
    pub trimmed_count: usize,
    pub clamped_count: usize,
    pub dropped_swallowed_count: usize,
    pub dropped_duplicate_count: usize,
    pub remaining_overlap_count: usize,
    pub channel_pitch_counts: BTreeMap<(u8, u8), usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceGuardSummary {
    pub total_input_notes: usize,
    pub total_output_notes: usize,
    pub total_conflicts_resolved: usize,
    pub total_remaining_conflicts: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ScopeKey {
    ChannelPitch(u8, u8),
    ChannelOnly(u8),
    PitchOnly(u8),
}

fn scope_key_for(note: &MidiNote, scope: OverlapScope) -> ScopeKey {
    match scope {
        OverlapScope::SamePitchPerChannel => ScopeKey::ChannelPitch(note.channel, note.pitch),
        OverlapScope::MonophonicPerChannel => ScopeKey::ChannelOnly(note.channel),
        OverlapScope::GlobalSamePitch => ScopeKey::PitchOnly(note.pitch),
    }
}

pub fn validate_policy(policy: &LegatoPolicy) -> Result<(), VoiceGuardError> {
    if policy.min_duration_ticks == 0 {
        return Err(VoiceGuardError::InvalidMinDuration {
            min_duration_ticks: policy.min_duration_ticks,
        });
    }
    if policy.max_extension_ticks == Some(0) {
        return Err(VoiceGuardError::MaxExtensionZero);
    }
    if let Some(filter) = &policy.channel_filter {
        for &channel in filter {
            if channel > MAX_MIDI_CHANNEL {
                return Err(VoiceGuardError::InvalidFilterChannel { channel });
            }
        }
    }
    Ok(())
}

pub fn validate_notes(notes: &[MidiNote]) -> Result<(), VoiceGuardError> {
    let mut seen_ids = BTreeSet::new();
    for note in notes {
        if !seen_ids.insert(note.id) {
            return Err(VoiceGuardError::DuplicateNoteId { note_id: note.id });
        }
        if note.channel > MAX_MIDI_CHANNEL {
            return Err(VoiceGuardError::InvalidChannel {
                note_id: note.id,
                channel: note.channel,
            });
        }
        if note.pitch > MAX_MIDI_PITCH {
            return Err(VoiceGuardError::InvalidPitch {
                note_id: note.id,
                pitch: note.pitch,
            });
        }
        if note.velocity == 0 || note.velocity > MAX_MIDI_VELOCITY {
            return Err(VoiceGuardError::InvalidVelocity {
                note_id: note.id,
                velocity: note.velocity,
            });
        }
        if note.release_velocity > MAX_MIDI_VELOCITY {
            return Err(VoiceGuardError::InvalidReleaseVelocity {
                note_id: note.id,
                release_velocity: note.release_velocity,
            });
        }
        if note.duration_ticks == 0 {
            return Err(VoiceGuardError::ZeroDuration { note_id: note.id });
        }
        if note.end_tick().is_none() {
            return Err(VoiceGuardError::TickOverflow {
                note_id: note.id,
                start_tick: note.start_tick,
                duration_ticks: note.duration_ticks,
            });
        }
    }
    Ok(())
}

fn sort_notes(notes: &mut [MidiNote]) {
    notes.sort_by_key(|note| (note.start_tick, note.channel, note.pitch, note.id));
}

pub fn detect_overlaps(
    notes: &[MidiNote],
    scope: OverlapScope,
    gap_ticks: u64,
) -> Result<Vec<OverlapConflict>, VoiceGuardError> {
    validate_notes(notes)?;
    let mut groups: BTreeMap<ScopeKey, Vec<&MidiNote>> = BTreeMap::new();
    for note in notes {
        groups
            .entry(scope_key_for(note, scope))
            .or_default()
            .push(note);
    }

    let mut conflicts = Vec::new();
    for group in groups.values_mut() {
        group.sort_by_key(|note| (note.start_tick, note.id));
        for pair in group.windows(2) {
            let first = pair[0];
            let second = pair[1];
            let first_end = first.end_tick().ok_or(VoiceGuardError::TickOverflow {
                note_id: first.id,
                start_tick: first.start_tick,
                duration_ticks: first.duration_ticks,
            })?;
            let safe_limit = second.start_tick.saturating_sub(gap_ticks);
            if first_end > safe_limit {
                conflicts.push(OverlapConflict {
                    first_note_id: first.id,
                    second_note_id: second.id,
                    channel: first.channel,
                    pitch: first.pitch,
                    overlap_ticks: first_end - safe_limit,
                });
            }
        }
    }

    conflicts.sort_by_key(|item| (item.first_note_id, item.second_note_id));
    Ok(conflicts)
}

pub fn is_voice_guard_clean(
    notes: &[MidiNote],
    scope: OverlapScope,
    gap_ticks: u64,
) -> Result<bool, VoiceGuardError> {
    Ok(detect_overlaps(notes, scope, gap_ticks)?.is_empty())
}

fn prefers_note(candidate: &MidiNote, current: &MidiNote) -> bool {
    (candidate.velocity, candidate.duration_ticks, candidate.id)
        > (current.velocity, current.duration_ticks, current.id)
}

fn dedupe_group(
    group: Vec<MidiNote>,
    audit: &mut Vec<TrimAuditEntry>,
    dropped_duplicate_count: &mut usize,
) -> Vec<MidiNote> {
    let mut by_start: BTreeMap<u64, Vec<MidiNote>> = BTreeMap::new();
    for note in group {
        by_start.entry(note.start_tick).or_default().push(note);
    }

    let mut result = Vec::new();
    for (_, mut bucket) in by_start {
        if bucket.len() == 1 {
            if let Some(single) = bucket.pop() {
                result.push(single);
            }
            continue;
        }
        let mut winner = bucket[0].clone();
        for item in &bucket[1..] {
            if prefers_note(item, &winner) {
                winner = item.clone();
            }
        }
        for item in bucket {
            if item.id == winner.id {
                result.push(item);
            } else {
                *dropped_duplicate_count += 1;
                audit.push(TrimAuditEntry {
                    note_id: item.id,
                    channel: item.channel,
                    pitch: item.pitch,
                    kind: TrimActionKind::DroppedDuplicateStart,
                    original_start: item.start_tick,
                    original_duration: item.duration_ticks,
                    new_duration: None,
                    reason: format!(
                        "同一起始时刻 {} 存在重复音符，保留力度更高的音符 {}",
                        item.start_tick, winner.id
                    ),
                });
            }
        }
    }
    result
}

pub fn apply_legato_overlap_trim(
    notes: &[MidiNote],
    policy: &LegatoPolicy,
) -> Result<VoiceGuardReport, VoiceGuardError> {
    validate_policy(policy)?;
    validate_notes(notes)?;

    let mut passthrough = Vec::new();
    let mut groups: BTreeMap<ScopeKey, Vec<MidiNote>> = BTreeMap::new();

    for note in notes {
        let should_process = match &policy.channel_filter {
            Some(filter) => filter.contains(&note.channel),
            None => true,
        };
        if should_process {
            groups
                .entry(scope_key_for(note, policy.scope))
                .or_default()
                .push(note.clone());
        } else {
            passthrough.push(note.clone());
        }
    }

    let mut output = passthrough;
    let mut audit = Vec::new();
    let mut extended_count = 0usize;
    let mut trimmed_count = 0usize;
    let mut clamped_count = 0usize;
    let mut dropped_swallowed_count = 0usize;
    let mut dropped_duplicate_count = 0usize;

    for group in groups.into_values() {
        let mut working = if policy.dedupe_identical_starts {
            dedupe_group(group, &mut audit, &mut dropped_duplicate_count)
        } else {
            group
        };
        working.sort_by_key(|note| (note.start_tick, note.id));

        let len = working.len();
        for idx in 0..len {
            let mut current = working[idx].clone();
            if idx + 1 >= len {
                output.push(current);
                continue;
            }
            let next = &working[idx + 1];
            let original_duration = current.duration_ticks;
            let current_end = current.end_tick().ok_or(VoiceGuardError::TickOverflow {
                note_id: current.id,
                start_tick: current.start_tick,
                duration_ticks: current.duration_ticks,
            })?;
            let safe_limit = next.start_tick.saturating_sub(policy.legato_gap_ticks);

            if current_end < safe_limit {
                if matches!(
                    policy.mode,
                    LegatoMode::PreserveExisting | LegatoMode::StrictTrim
                ) {
                    let raw_target = safe_limit.saturating_sub(current.start_tick);
                    let target_duration = match policy.max_extension_ticks {
                        Some(max_ext) => {
                            let capped = original_duration.saturating_add(max_ext);
                            raw_target.min(capped)
                        }
                        None => raw_target,
                    };
                    if target_duration > original_duration {
                        current.duration_ticks = target_duration;
                        extended_count += 1;
                        audit.push(TrimAuditEntry {
                            note_id: current.id,
                            channel: current.channel,
                            pitch: current.pitch,
                            kind: TrimActionKind::Extended,
                            original_start: current.start_tick,
                            original_duration,
                            new_duration: Some(target_duration),
                            reason: format!(
                                "向下一音符 {} 延伸连奏，时值由 {} 调整为 {}",
                                next.id, original_duration, target_duration
                            ),
                        });
                    }
                }
                output.push(current);
            } else if current_end > safe_limit {
                if matches!(
                    policy.mode,
                    LegatoMode::StrictTrim | LegatoMode::OverlapTrimOnly
                ) {
                    let trimmed_duration = safe_limit.saturating_sub(current.start_tick);
                    if trimmed_duration < policy.min_duration_ticks {
                        if policy.drop_swallowed_notes {
                            dropped_swallowed_count += 1;
                            audit.push(TrimAuditEntry {
                                note_id: current.id,
                                channel: current.channel,
                                pitch: current.pitch,
                                kind: TrimActionKind::DroppedSwallowed,
                                original_start: current.start_tick,
                                original_duration,
                                new_duration: None,
                                reason: format!(
                                    "与音符 {} 重叠截断后低于最小时值 {}，已丢弃被吞没音符",
                                    next.id, policy.min_duration_ticks
                                ),
                            });
                            continue;
                        } else {
                            current.duration_ticks = policy.min_duration_ticks;
                            clamped_count += 1;
                            audit.push(TrimAuditEntry {
                                note_id: current.id,
                                channel: current.channel,
                                pitch: current.pitch,
                                kind: TrimActionKind::ClampedToMinDuration,
                                original_start: current.start_tick,
                                original_duration,
                                new_duration: Some(current.duration_ticks),
                                reason: format!(
                                    "与音符 {} 重叠截断后不足最小时值，已钳制为 {}",
                                    next.id, policy.min_duration_ticks
                                ),
                            });
                        }
                    } else {
                        current.duration_ticks = trimmed_duration;
                        trimmed_count += 1;
                        audit.push(TrimAuditEntry {
                            note_id: current.id,
                            channel: current.channel,
                            pitch: current.pitch,
                            kind: TrimActionKind::TrimmedOverlap,
                            original_start: current.start_tick,
                            original_duration,
                            new_duration: Some(trimmed_duration),
                            reason: format!(
                                "与后续音符 {} 存在重叠风险，已截断至 {}",
                                next.id, trimmed_duration
                            ),
                        });
                    }
                }
                output.push(current);
            } else {
                output.push(current);
            }
        }
    }

    sort_notes(&mut output);
    let remaining_overlap_count =
        detect_overlaps(&output, policy.scope, policy.legato_gap_ticks)?.len();

    let mut channel_pitch_counts: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    for note in &output {
        *channel_pitch_counts
            .entry((note.channel, note.pitch))
            .or_insert(0) += 1;
    }

    Ok(VoiceGuardReport {
        notes: output,
        audit,
        extended_count,
        trimmed_count,
        clamped_count,
        dropped_swallowed_count,
        dropped_duplicate_count,
        remaining_overlap_count,
        channel_pitch_counts,
    })
}

pub fn summarize_report(input_count: usize, report: &VoiceGuardReport) -> VoiceGuardSummary {
    let total_conflicts_resolved = report
        .trimmed_count
        .saturating_add(report.clamped_count)
        .saturating_add(report.dropped_swallowed_count)
        .saturating_add(report.dropped_duplicate_count);
    VoiceGuardSummary {
        total_input_notes: input_count,
        total_output_notes: report.notes.len(),
        total_conflicts_resolved,
        total_remaining_conflicts: report.remaining_overlap_count,
    }
}

#[cfg(test)]
mod tests;
