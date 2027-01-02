use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drop3VoicingError {
    EmptyChordNotes,
    TooFewVoicesForDrop3 {
        actual: usize,
        required: usize,
    },
    TooManyVoices {
        actual: usize,
        max: usize,
    },
    NoteOutOfMidiRange {
        note: u8,
    },
    InvalidRegisterBounds {
        low: u8,
        high: u8,
    },
    InvalidLowIntervalLimit {
        threshold_midi: u8,
        min_interval_semitones: u8,
    },
    InvalidSpreadFactor {
        factor_permille: u16,
    },
    FoldUnresolvable {
        note: u8,
        low: u8,
        high: u8,
    },
    BassMuddyThresholdInvalid {
        bass_ceiling: u8,
        interval_semitones: u8,
    },
    DuplicateVoicePitch {
        note: u8,
    },
    EmptyBatch,
    SnapshotRevisionRegression {
        previous: u64,
        current: u64,
    },
    VoiceCountMismatch {
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for Drop3VoicingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChordNotes => write!(formatter, "和弦音符列表不能为空"),
            Self::TooFewVoicesForDrop3 { actual, required } => {
                write!(
                    formatter,
                    "当前声部数 {} 少于排列模式所需最小值 {}",
                    actual, required
                )
            }
            Self::TooManyVoices { actual, max } => {
                write!(formatter, "和弦声部数量 {} 超过允许上限 {}", actual, max)
            }
            Self::NoteOutOfMidiRange { note } => {
                write!(formatter, "MIDI 音符编号 {} 超出合法范围 0..=127", note)
            }
            Self::InvalidRegisterBounds { low, high } => {
                write!(
                    formatter,
                    "音域边界无效：下界 {} 不得大于上界 {}",
                    low, high
                )
            }
            Self::InvalidLowIntervalLimit {
                threshold_midi,
                min_interval_semitones,
            } => {
                write!(
                    formatter,
                    "低音区最小音程限制无效：阈值 {}，最小音程 {}",
                    threshold_midi, min_interval_semitones
                )
            }
            Self::InvalidSpreadFactor { factor_permille } => {
                write!(
                    formatter,
                    "开放展开系数 {} 千分比超出有效范围 0..=2000",
                    factor_permille
                )
            }
            Self::FoldUnresolvable { note, low, high } => {
                write!(
                    formatter,
                    "音符 {} 无法折叠至目标音域 {}..={}",
                    note, low, high
                )
            }
            Self::BassMuddyThresholdInvalid {
                bass_ceiling,
                interval_semitones,
            } => {
                write!(
                    formatter,
                    "低音泥泞回避阈值无效：低音上限 {}，最小音程 {}",
                    bass_ceiling, interval_semitones
                )
            }
            Self::DuplicateVoicePitch { note } => {
                write!(
                    formatter,
                    "检测到重复声部音高 {}，严格去重模式禁止同音叠置",
                    note
                )
            }
            Self::EmptyBatch => write!(formatter, "批处理和弦序列不能为空"),
            Self::SnapshotRevisionRegression { previous, current } => {
                write!(
                    formatter,
                    "快照版本号回退：先前为 {}，当前为 {}",
                    previous, current
                )
            }
            Self::VoiceCountMismatch { expected, actual } => {
                write!(
                    formatter,
                    "声部数量不匹配：预期 {}，实际 {}",
                    expected, actual
                )
            }
        }
    }
}

impl Error for Drop3VoicingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoicingSpreadMode {
    ClosePosition,
    Drop2,
    Drop3,
    Drop2And4,
    OpenSpread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RegisterFoldPolicy {
    ClampOctave,
    PreferUpper,
    PreferLower,
    StrictReject,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MudRiskLevel {
    Clean,
    Mild,
    Moderate,
    Severe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LowIntervalRule {
    pub ceiling_midi: u8,
    pub min_semitones: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drop3VoicingConfig {
    pub mode: VoicingSpreadMode,
    pub register_low: u8,
    pub register_high: u8,
    pub bass_mud_ceiling: u8,
    pub low_interval_min_semitones: u8,
    pub sub_bass_ceiling: u8,
    pub sub_bass_min_semitones: u8,
    pub max_total_span_semitones: u8,
    pub spread_factor_permille: u16,
    pub fold_policy: RegisterFoldPolicy,
    pub deduplicate_pitches: bool,
    pub preserve_top_melody: bool,
    pub preserve_lowest_root: bool,
    pub max_voices: usize,
}

impl Default for Drop3VoicingConfig {
    fn default() -> Self {
        Self {
            mode: VoicingSpreadMode::Drop3,
            register_low: 36,
            register_high: 84,
            bass_mud_ceiling: 48,
            low_interval_min_semitones: 7,
            sub_bass_ceiling: 36,
            sub_bass_min_semitones: 12,
            max_total_span_semitones: 42,
            spread_factor_permille: 1000,
            fold_policy: RegisterFoldPolicy::ClampOctave,
            deduplicate_pitches: true,
            preserve_top_melody: true,
            preserve_lowest_root: true,
            max_voices: 12,
        }
    }
}

impl Drop3VoicingConfig {
    pub fn validate(&self) -> Result<(), Drop3VoicingError> {
        if self.register_low > 127 {
            return Err(Drop3VoicingError::NoteOutOfMidiRange {
                note: self.register_low,
            });
        }
        if self.register_high > 127 {
            return Err(Drop3VoicingError::NoteOutOfMidiRange {
                note: self.register_high,
            });
        }
        if self.register_low > self.register_high {
            return Err(Drop3VoicingError::InvalidRegisterBounds {
                low: self.register_low,
                high: self.register_high,
            });
        }
        if self.bass_mud_ceiling > 127 || self.low_interval_min_semitones > 24 {
            return Err(Drop3VoicingError::BassMuddyThresholdInvalid {
                bass_ceiling: self.bass_mud_ceiling,
                interval_semitones: self.low_interval_min_semitones,
            });
        }
        if self.sub_bass_ceiling > 127 || self.sub_bass_min_semitones > 24 {
            return Err(Drop3VoicingError::InvalidLowIntervalLimit {
                threshold_midi: self.sub_bass_ceiling,
                min_interval_semitones: self.sub_bass_min_semitones,
            });
        }
        if self.spread_factor_permille > 2000 {
            return Err(Drop3VoicingError::InvalidSpreadFactor {
                factor_permille: self.spread_factor_permille,
            });
        }
        if self.max_voices == 0 {
            return Err(Drop3VoicingError::TooManyVoices { actual: 0, max: 0 });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuddyPairDiagnostic {
    pub lower_note: u8,
    pub upper_note: u8,
    pub interval_semitones: u8,
    pub required_min_semitones: u8,
    pub deficit_semitones: u8,
    pub risk_level: MudRiskLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoldAdjustment {
    pub original_note: u8,
    pub folded_note: u8,
    pub octave_shift: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingResult {
    pub mode: VoicingSpreadMode,
    pub input_notes: Vec<u8>,
    pub output_notes: Vec<u8>,
    pub dropped_voice_indices: Vec<usize>,
    pub total_span_semitones: u8,
    pub bass_interval_semitones: Option<u8>,
    pub muddy_pairs: Vec<MuddyPairDiagnostic>,
    pub fold_adjustments: Vec<FoldAdjustment>,
    pub mud_score_permille: u16,
    pub is_mud_free: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingQualityMetrics {
    pub span_semitones: u8,
    pub mean_gap_milli: u32,
    pub max_gap_semitones: u8,
    pub min_gap_semitones: u8,
    pub low_density_count: usize,
    pub unique_pitch_classes: BTreeSet<u8>,
    pub mud_score_permille: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingAuditLedger {
    pub revision: u64,
    pub entries: BTreeMap<usize, VoicingResult>,
    pub total_muddy_pairs: usize,
    pub total_fold_adjustments: usize,
    pub max_span_seen: u8,
    pub mud_free_count: usize,
}

impl VoicingAuditLedger {
    pub fn new(revision: u64) -> Self {
        Self {
            revision,
            entries: BTreeMap::new(),
            total_muddy_pairs: 0,
            total_fold_adjustments: 0,
            max_span_seen: 0,
            mud_free_count: 0,
        }
    }

    pub fn advance_revision(&mut self, next_revision: u64) -> Result<(), Drop3VoicingError> {
        if next_revision < self.revision {
            return Err(Drop3VoicingError::SnapshotRevisionRegression {
                previous: self.revision,
                current: next_revision,
            });
        }
        self.revision = next_revision;
        Ok(())
    }

    pub fn record(&mut self, index: usize, result: VoicingResult) {
        if let Some(previous) = self.entries.remove(&index) {
            self.total_muddy_pairs = self
                .total_muddy_pairs
                .saturating_sub(previous.muddy_pairs.len());
            self.total_fold_adjustments = self
                .total_fold_adjustments
                .saturating_sub(previous.fold_adjustments.len());
            if previous.is_mud_free {
                self.mud_free_count = self.mud_free_count.saturating_sub(1);
            }
        }
        self.total_muddy_pairs = self
            .total_muddy_pairs
            .saturating_add(result.muddy_pairs.len());
        self.total_fold_adjustments = self
            .total_fold_adjustments
            .saturating_add(result.fold_adjustments.len());
        if result.total_span_semitones > self.max_span_seen {
            self.max_span_seen = result.total_span_semitones;
        }
        if result.is_mud_free {
            self.mud_free_count = self.mud_free_count.saturating_add(1);
        }
        self.entries.insert(index, result);
        let mut recomputed_max = 0u8;
        for entry in self.entries.values() {
            if entry.total_span_semitones > recomputed_max {
                recomputed_max = entry.total_span_semitones;
            }
        }
        self.max_span_seen = recomputed_max;
    }

    pub fn entry_count(&self) -> usize {
        self.entries.len()
    }
}

pub fn default_low_interval_rules() -> Vec<LowIntervalRule> {
    vec![
        LowIntervalRule {
            ceiling_midi: 36,
            min_semitones: 12,
        },
        LowIntervalRule {
            ceiling_midi: 40,
            min_semitones: 7,
        },
        LowIntervalRule {
            ceiling_midi: 45,
            min_semitones: 5,
        },
        LowIntervalRule {
            ceiling_midi: 48,
            min_semitones: 4,
        },
        LowIntervalRule {
            ceiling_midi: 52,
            min_semitones: 3,
        },
        LowIntervalRule {
            ceiling_midi: 57,
            min_semitones: 2,
        },
    ]
}

pub fn validate_midi_notes(
    notes: &[u8],
    max_voices: usize,
    deduplicate: bool,
) -> Result<Vec<u8>, Drop3VoicingError> {
    if notes.is_empty() {
        return Err(Drop3VoicingError::EmptyChordNotes);
    }
    if notes.len() > max_voices {
        return Err(Drop3VoicingError::TooManyVoices {
            actual: notes.len(),
            max: max_voices,
        });
    }
    let mut seen = BTreeSet::new();
    let mut cleaned = Vec::with_capacity(notes.len());
    for &note in notes {
        if note > 127 {
            return Err(Drop3VoicingError::NoteOutOfMidiRange { note });
        }
        if seen.contains(&note) {
            if !deduplicate {
                return Err(Drop3VoicingError::DuplicateVoicePitch { note });
            }
            continue;
        }
        seen.insert(note);
        cleaned.push(note);
    }
    cleaned.sort_unstable();
    if cleaned.is_empty() {
        return Err(Drop3VoicingError::EmptyChordNotes);
    }
    Ok(cleaned)
}

pub fn apply_drop_transform(
    sorted: &[u8],
    mode: VoicingSpreadMode,
) -> Result<(Vec<u8>, Vec<usize>), Drop3VoicingError> {
    if sorted.is_empty() {
        return Err(Drop3VoicingError::EmptyChordNotes);
    }
    let len = sorted.len();
    let mut transformed = sorted.to_vec();
    let mut dropped_indices = Vec::new();
    match mode {
        VoicingSpreadMode::ClosePosition => {}
        VoicingSpreadMode::Drop2 => {
            if len < 4 {
                return Err(Drop3VoicingError::TooFewVoicesForDrop3 {
                    actual: len,
                    required: 4,
                });
            }
            let idx = len - 2;
            transformed[idx] = transformed[idx].saturating_sub(12);
            dropped_indices.push(idx);
        }
        VoicingSpreadMode::Drop3 => {
            if len < 4 {
                return Err(Drop3VoicingError::TooFewVoicesForDrop3 {
                    actual: len,
                    required: 4,
                });
            }
            let idx = len - 3;
            transformed[idx] = transformed[idx].saturating_sub(12);
            dropped_indices.push(idx);
        }
        VoicingSpreadMode::Drop2And4 => {
            if len < 4 {
                return Err(Drop3VoicingError::TooFewVoicesForDrop3 {
                    actual: len,
                    required: 4,
                });
            }
            let idx_two = len - 2;
            let idx_four = len - 4;
            transformed[idx_two] = transformed[idx_two].saturating_sub(12);
            transformed[idx_four] = transformed[idx_four].saturating_sub(12);
            dropped_indices.push(idx_four);
            dropped_indices.push(idx_two);
        }
        VoicingSpreadMode::OpenSpread => {
            for (idx, note) in transformed.iter_mut().enumerate() {
                if idx == 0 {
                    continue;
                }
                if idx % 2 == 1 {
                    *note = (*note).saturating_add(12).min(127);
                } else if *note >= 24 {
                    *note = note.saturating_sub(12);
                    dropped_indices.push(idx);
                }
            }
        }
    }
    transformed.sort_unstable();
    Ok((transformed, dropped_indices))
}

pub fn required_min_interval(
    lower_note: u8,
    config: &Drop3VoicingConfig,
    rules: &[LowIntervalRule],
) -> u8 {
    let mut required = 0u8;
    for rule in rules {
        if lower_note <= rule.ceiling_midi && rule.min_semitones > required {
            required = rule.min_semitones;
        }
    }
    if lower_note <= config.sub_bass_ceiling && config.sub_bass_min_semitones > required {
        required = config.sub_bass_min_semitones;
    } else if lower_note <= config.bass_mud_ceiling && config.low_interval_min_semitones > required
    {
        required = config.low_interval_min_semitones;
    }
    required
}

pub fn classify_mud_risk(deficit_semitones: u8) -> MudRiskLevel {
    if deficit_semitones == 0 {
        MudRiskLevel::Clean
    } else if deficit_semitones <= 2 {
        MudRiskLevel::Mild
    } else if deficit_semitones <= 5 {
        MudRiskLevel::Moderate
    } else {
        MudRiskLevel::Severe
    }
}

pub fn diagnose_bass_muddiness(
    sorted: &[u8],
    config: &Drop3VoicingConfig,
    rules: &[LowIntervalRule],
) -> Vec<MuddyPairDiagnostic> {
    let mut diagnostics = Vec::new();
    for pair in sorted.windows(2) {
        let lower_note = pair[0];
        let upper_note = pair[1];
        if lower_note > config.bass_mud_ceiling && lower_note > 57 {
            continue;
        }
        let interval = upper_note.saturating_sub(lower_note);
        let required = required_min_interval(lower_note, config, rules);
        if required > 0 && interval < required {
            let deficit = required.saturating_sub(interval);
            diagnostics.push(MuddyPairDiagnostic {
                lower_note,
                upper_note,
                interval_semitones: interval,
                required_min_semitones: required,
                deficit_semitones: deficit,
                risk_level: classify_mud_risk(deficit),
            });
        }
    }
    diagnostics
}

pub fn fold_note_into_register(
    note: u8,
    config: &Drop3VoicingConfig,
) -> Result<FoldAdjustment, Drop3VoicingError> {
    if note > 127 {
        return Err(Drop3VoicingError::NoteOutOfMidiRange { note });
    }
    let low = config.register_low;
    let high = config.register_high;
    if note >= low && note <= high {
        return Ok(FoldAdjustment {
            original_note: note,
            folded_note: note,
            octave_shift: 0,
        });
    }
    if matches!(config.fold_policy, RegisterFoldPolicy::StrictReject) {
        return Err(Drop3VoicingError::FoldUnresolvable { note, low, high });
    }
    let mut current = i16::from(note);
    let mut shift = 0i8;
    let low_i = i16::from(low);
    let high_i = i16::from(high);
    while current < low_i {
        let next = current + 12;
        if next > 127 {
            return Err(Drop3VoicingError::FoldUnresolvable { note, low, high });
        }
        current = next;
        shift = shift.saturating_add(1);
    }
    while current > high_i {
        let next = current - 12;
        if next < 0 {
            return Err(Drop3VoicingError::FoldUnresolvable { note, low, high });
        }
        current = next;
        shift = shift.saturating_sub(1);
    }
    if current < low_i || current > high_i {
        let fallback = match config.fold_policy {
            RegisterFoldPolicy::PreferUpper => high_i,
            RegisterFoldPolicy::PreferLower => low_i,
            RegisterFoldPolicy::ClampOctave => {
                if current < low_i {
                    low_i
                } else {
                    high_i
                }
            }
            RegisterFoldPolicy::StrictReject => {
                return Err(Drop3VoicingError::FoldUnresolvable { note, low, high });
            }
        };
        current = fallback;
    }
    let folded = u8::try_from(current).map_err(|_| Drop3VoicingError::FoldUnresolvable {
        note,
        low,
        high,
    })?;
    Ok(FoldAdjustment {
        original_note: note,
        folded_note: folded,
        octave_shift: shift,
    })
}

pub fn resolve_bass_muddiness(
    notes: &mut [u8],
    config: &Drop3VoicingConfig,
    rules: &[LowIntervalRule],
) {
    notes.sort_unstable();
    let max_passes = notes.len().saturating_mul(2).max(2);
    for _pass in 0..max_passes {
        let mut changed = false;
        let len = notes.len();
        for idx in 0..len.saturating_sub(1) {
            let lower = notes[idx];
            let upper = notes[idx + 1];
            let required = required_min_interval(lower, config, rules);
            if required == 0 {
                continue;
            }
            let interval = upper.saturating_sub(lower);
            if interval < required {
                let candidate = upper.saturating_add(12);
                let is_protected_top = config.preserve_top_melody && idx + 1 == len - 1;
                if candidate <= config.register_high && candidate <= 127 && !is_protected_top {
                    notes[idx + 1] = candidate;
                    changed = true;
                    break;
                }
                let is_protected_root = config.preserve_lowest_root && idx == 0;
                if !is_protected_root
                    && lower >= 12
                    && lower.saturating_sub(12) >= config.register_low
                {
                    notes[idx] = lower.saturating_sub(12);
                    changed = true;
                    break;
                }
            }
        }
        if !changed {
            break;
        }
        notes.sort_unstable();
    }
}

pub fn compute_mud_score_permille(diagnostics: &[MuddyPairDiagnostic]) -> u16 {
    if diagnostics.is_empty() {
        return 0;
    }
    let mut raw = 0u32;
    for diag in diagnostics {
        let weight = match diag.risk_level {
            MudRiskLevel::Clean => 0u32,
            MudRiskLevel::Mild => 120u32,
            MudRiskLevel::Moderate => 280u32,
            MudRiskLevel::Severe => 450u32,
        };
        let penalty = weight.saturating_add(u32::from(diag.deficit_semitones).saturating_mul(30));
        raw = raw.saturating_add(penalty);
    }
    raw.min(1000) as u16
}

pub fn compute_voicing_metrics(
    sorted: &[u8],
    config: &Drop3VoicingConfig,
    diagnostics: &[MuddyPairDiagnostic],
) -> VoicingQualityMetrics {
    let span_semitones = match (sorted.first(), sorted.last()) {
        (Some(&low), Some(&high)) => high.saturating_sub(low),
        _ => 0,
    };
    let mut gap_sum = 0u32;
    let mut gap_count = 0u32;
    let mut max_gap = 0u8;
    let mut min_gap = if sorted.len() > 1 { u8::MAX } else { 0 };
    for pair in sorted.windows(2) {
        let gap = pair[1].saturating_sub(pair[0]);
        gap_sum = gap_sum.saturating_add(u32::from(gap));
        gap_count = gap_count.saturating_add(1);
        if gap > max_gap {
            max_gap = gap;
        }
        if gap < min_gap {
            min_gap = gap;
        }
    }
    let mean_gap_milli = if gap_count > 0 {
        gap_sum.saturating_mul(1000) / gap_count
    } else {
        0
    };
    let low_density_count = sorted
        .iter()
        .filter(|&&note| note <= config.bass_mud_ceiling)
        .count();
    let mut unique_pitch_classes = BTreeSet::new();
    for &note in sorted {
        unique_pitch_classes.insert(note % 12);
    }
    VoicingQualityMetrics {
        span_semitones,
        mean_gap_milli,
        max_gap_semitones: max_gap,
        min_gap_semitones: min_gap,
        low_density_count,
        unique_pitch_classes,
        mud_score_permille: compute_mud_score_permille(diagnostics),
    }
}

pub fn transform_chord_voicing(
    notes: &[u8],
    config: &Drop3VoicingConfig,
) -> Result<VoicingResult, Drop3VoicingError> {
    config.validate()?;
    let input_notes = validate_midi_notes(notes, config.max_voices, config.deduplicate_pitches)?;
    let (mut working, dropped_voice_indices) = apply_drop_transform(&input_notes, config.mode)?;
    let rules = default_low_interval_rules();

    let mut fold_adjustments = Vec::new();
    for note in &mut working {
        let adj = fold_note_into_register(*note, config)?;
        if adj.folded_note != adj.original_note {
            *note = adj.folded_note;
            fold_adjustments.push(adj);
        }
    }
    working.sort_unstable();

    if config.spread_factor_permille > 1000 && working.len() >= 3 {
        let extra = (config.spread_factor_permille.saturating_sub(1000)) / 500;
        let len = working.len();
        if extra > 0 {
            let target_idx = len - 1;
            let boost = working[target_idx].saturating_add(12);
            if boost <= config.register_high && boost <= 127 {
                working[target_idx] = boost;
            }
        }
        working.sort_unstable();
    }

    resolve_bass_muddiness(&mut working, config, &rules);

    let muddy_pairs = diagnose_bass_muddiness(&working, config, &rules);
    let mud_score_permille = compute_mud_score_permille(&muddy_pairs);
    let is_mud_free = muddy_pairs.is_empty();
    let total_span_semitones = match (working.first(), working.last()) {
        (Some(&low), Some(&high)) => high.saturating_sub(low),
        _ => 0,
    };
    let bass_interval_semitones = if working.len() >= 2 {
        Some(working[1].saturating_sub(working[0]))
    } else {
        None
    };

    Ok(VoicingResult {
        mode: config.mode,
        input_notes,
        output_notes: working,
        dropped_voice_indices,
        total_span_semitones,
        bass_interval_semitones,
        muddy_pairs,
        fold_adjustments,
        mud_score_permille,
        is_mud_free,
    })
}

pub fn transform_chord_progression(
    chords: &[Vec<u8>],
    config: &Drop3VoicingConfig,
    initial_revision: u64,
) -> Result<VoicingAuditLedger, Drop3VoicingError> {
    if chords.is_empty() {
        return Err(Drop3VoicingError::EmptyBatch);
    }
    config.validate()?;
    let mut ledger = VoicingAuditLedger::new(initial_revision);
    for (idx, chord) in chords.iter().enumerate() {
        let result = transform_chord_voicing(chord, config)?;
        ledger.record(idx, result);
    }
    Ok(ledger)
}

pub fn voice_leading_distance(prev: &[u8], next: &[u8]) -> Result<u32, Drop3VoicingError> {
    if prev.len() != next.len() {
        return Err(Drop3VoicingError::VoiceCountMismatch {
            expected: prev.len(),
            actual: next.len(),
        });
    }
    let mut a = prev.to_vec();
    let mut b = next.to_vec();
    a.sort_unstable();
    b.sort_unstable();
    let mut distance = 0u32;
    for (x, y) in a.iter().zip(b.iter()) {
        distance = distance.saturating_add(u32::from(x.abs_diff(*y)));
    }
    Ok(distance)
}

#[cfg(test)]
mod tests;
