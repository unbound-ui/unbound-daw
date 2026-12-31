use core::fmt;
use std::collections::BTreeSet;
use std::error::Error;

const MAX_MIDI_PITCH: u8 = 127;
const PITCH_CLASSES_PER_OCTAVE: u8 = 12;
const PERFECT_FIFTH_SEMITONES: u8 = 7;
const MAX_VOICES: usize = 8;
const MAX_CANDIDATES_LIMIT: usize = 32;
const DEFAULT_MOVEMENT_WEIGHT: u32 = 10;
const DEFAULT_LEAP_THRESHOLD: u8 = 5;
const DEFAULT_LEAP_PENALTY: u32 = 8;
const DEFAULT_COMMON_TONE_BONUS: u32 = 4;
const DEFAULT_CROSSING_PENALTY: u32 = 80;
const DEFAULT_PARALLEL_FIFTH_PENALTY: u32 = 60;
const DEFAULT_PARALLEL_OCTAVE_PENALTY: u32 = 60;
const DEFAULT_MAX_CANDIDATES: usize = 8;
const MAX_OCTAVE_SPREAD_VARIANTS: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceLeadingSpecError {
    EmptyChord,
    TooManyVoices,
    PitchOutOfRange,
    PitchClassOutOfRange,
    DuplicatePitchClass,
    InvalidPitchRange,
    RangeTooNarrow,
    VoiceCountMismatch,
    InvalidConfig,
    UnsatisfiableVoicing,
}

impl fmt::Display for VoiceLeadingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::EmptyChord => "和弦音高列表不能为空",
            Self::TooManyVoices => "声部数量超出规范上限八",
            Self::PitchOutOfRange => "音高超出合法范围零至一百二十七",
            Self::PitchClassOutOfRange => "音级超出合法范围零至十一",
            Self::DuplicatePitchClass => "目标和弦包含重复音级",
            Self::InvalidPitchRange => "目标音域下限不能高于上限",
            Self::RangeTooNarrow => "目标音域宽度不足以容纳全部声部",
            Self::VoiceCountMismatch => "前后和弦声部数量不一致",
            Self::InvalidConfig => "声部导进代价配置参数不合法",
            Self::UnsatisfiableVoicing => "目标音域内不存在合法的和弦转位配置",
        };
        f.write_str(message)
    }
}

impl Error for VoiceLeadingSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PitchRange {
    pub min: u8,
    pub max: u8,
}

impl PitchRange {
    pub fn new(min: u8, max: u8) -> Result<Self, VoiceLeadingSpecError> {
        if min > MAX_MIDI_PITCH || max > MAX_MIDI_PITCH {
            return Err(VoiceLeadingSpecError::PitchOutOfRange);
        }
        if min > max {
            return Err(VoiceLeadingSpecError::InvalidPitchRange);
        }
        Ok(Self { min, max })
    }

    pub fn contains(self, pitch: u8) -> bool {
        pitch >= self.min && pitch <= self.max
    }

    pub fn span(self) -> u8 {
        self.max.saturating_sub(self.min)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceLeadingConfig {
    pub movement_weight: u32,
    pub leap_threshold: u8,
    pub leap_penalty: u32,
    pub common_tone_bonus: u32,
    pub crossing_penalty: u32,
    pub parallel_fifth_penalty: u32,
    pub parallel_octave_penalty: u32,
    pub max_candidates: usize,
}

impl Default for VoiceLeadingConfig {
    fn default() -> Self {
        Self {
            movement_weight: DEFAULT_MOVEMENT_WEIGHT,
            leap_threshold: DEFAULT_LEAP_THRESHOLD,
            leap_penalty: DEFAULT_LEAP_PENALTY,
            common_tone_bonus: DEFAULT_COMMON_TONE_BONUS,
            crossing_penalty: DEFAULT_CROSSING_PENALTY,
            parallel_fifth_penalty: DEFAULT_PARALLEL_FIFTH_PENALTY,
            parallel_octave_penalty: DEFAULT_PARALLEL_OCTAVE_PENALTY,
            max_candidates: DEFAULT_MAX_CANDIDATES,
        }
    }
}

impl VoiceLeadingConfig {
    pub fn validate(&self) -> Result<(), VoiceLeadingSpecError> {
        if self.movement_weight == 0 {
            return Err(VoiceLeadingSpecError::InvalidConfig);
        }
        if self.max_candidates == 0 || self.max_candidates > MAX_CANDIDATES_LIMIT {
            return Err(VoiceLeadingSpecError::InvalidConfig);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionType {
    Static,
    Oblique,
    Similar,
    Parallel,
    Contrary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceViolationKind {
    VoiceCrossing,
    ParallelFifth,
    ParallelOctave,
    OutOfRange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceViolation {
    pub kind: VoiceViolationKind,
    pub lower_voice: usize,
    pub upper_voice: usize,
    pub from_pair: (u8, u8),
    pub to_pair: (u8, u8),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MovementCostMatrix {
    pub rows: usize,
    pub cols: usize,
    pub cells: Vec<Vec<u32>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceAssignment {
    pub target_indices: Vec<usize>,
    pub target_pitches: Vec<u8>,
    pub semitone_deltas: Vec<i8>,
    pub total_cost: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoicingCandidate {
    pub inversion: usize,
    pub bass_pitch_class: u8,
    pub pitches: Vec<u8>,
    pub assignment: VoiceAssignment,
    pub movement_cost: u32,
    pub violation_penalty: u32,
    pub violations: Vec<VoiceViolation>,
    pub total_score: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceLeadingReport {
    pub previous: Vec<u8>,
    pub best: VoicingCandidate,
    pub alternatives: Vec<VoicingCandidate>,
    pub cost_matrix: MovementCostMatrix,
}

pub fn validate_pitch(pitch: u8) -> Result<u8, VoiceLeadingSpecError> {
    if pitch > MAX_MIDI_PITCH {
        return Err(VoiceLeadingSpecError::PitchOutOfRange);
    }
    Ok(pitch)
}

pub fn validate_chord(pitches: &[u8]) -> Result<Vec<u8>, VoiceLeadingSpecError> {
    if pitches.is_empty() {
        return Err(VoiceLeadingSpecError::EmptyChord);
    }
    if pitches.len() > MAX_VOICES {
        return Err(VoiceLeadingSpecError::TooManyVoices);
    }
    let mut validated = Vec::with_capacity(pitches.len());
    for &pitch in pitches {
        validated.push(validate_pitch(pitch)?);
    }
    Ok(validated)
}

pub fn validate_pitch_classes(pitch_classes: &[u8]) -> Result<Vec<u8>, VoiceLeadingSpecError> {
    if pitch_classes.is_empty() {
        return Err(VoiceLeadingSpecError::EmptyChord);
    }
    if pitch_classes.len() > MAX_VOICES {
        return Err(VoiceLeadingSpecError::TooManyVoices);
    }
    let mut seen = BTreeSet::new();
    let mut validated = Vec::with_capacity(pitch_classes.len());
    for &pc in pitch_classes {
        if pc >= PITCH_CLASSES_PER_OCTAVE {
            return Err(VoiceLeadingSpecError::PitchClassOutOfRange);
        }
        if !seen.insert(pc) {
            return Err(VoiceLeadingSpecError::DuplicatePitchClass);
        }
        validated.push(pc);
    }
    Ok(validated)
}

pub fn clamp_pitch_to_range(pitch: u8, range: PitchRange) -> Result<u8, VoiceLeadingSpecError> {
    validate_pitch(pitch)?;
    let validated = PitchRange::new(range.min, range.max)?;
    if validated.contains(pitch) {
        return Ok(pitch);
    }
    let pc = pitch % PITCH_CLASSES_PER_OCTAVE;
    let mut best_pitch: Option<u8> = None;
    let mut best_distance: u8 = u8::MAX;
    let mut candidate = validated.min;
    loop {
        if candidate % PITCH_CLASSES_PER_OCTAVE == pc {
            let distance = pitch.abs_diff(candidate);
            let should_replace = match best_pitch {
                None => true,
                Some(current_best) => {
                    distance < best_distance
                        || (distance == best_distance && candidate < current_best)
                }
            };
            if should_replace {
                best_pitch = Some(candidate);
                best_distance = distance;
            }
        }
        if candidate == validated.max {
            break;
        }
        candidate = candidate.saturating_add(1);
    }
    if let Some(found) = best_pitch {
        return Ok(found);
    }
    if pitch < validated.min {
        Ok(validated.min)
    } else {
        Ok(validated.max)
    }
}

pub fn clamp_chord_to_range(
    pitches: &[u8],
    range: PitchRange,
) -> Result<Vec<u8>, VoiceLeadingSpecError> {
    let validated_range = PitchRange::new(range.min, range.max)?;
    let validated_chord = validate_chord(pitches)?;
    let mut clamped = Vec::with_capacity(validated_chord.len());
    for pitch in validated_chord {
        clamped.push(clamp_pitch_to_range(pitch, validated_range)?);
    }
    Ok(clamped)
}

pub fn movement_pair_cost(from: u8, to: u8, config: &VoiceLeadingConfig) -> u32 {
    let semitones = u32::from(from.abs_diff(to));
    if semitones == 0 {
        return 0;
    }
    let mut cost = semitones.saturating_mul(config.movement_weight);
    if semitones >= u32::from(config.leap_threshold) {
        let excess = semitones
            .saturating_sub(u32::from(config.leap_threshold))
            .saturating_add(1);
        cost = cost.saturating_add(excess.saturating_mul(config.leap_penalty));
    }
    cost
}

pub fn build_movement_cost_matrix(
    previous: &[u8],
    target: &[u8],
    config: &VoiceLeadingConfig,
) -> Result<MovementCostMatrix, VoiceLeadingSpecError> {
    config.validate()?;
    let prev = validate_chord(previous)?;
    let next = validate_chord(target)?;
    if prev.len() != next.len() {
        return Err(VoiceLeadingSpecError::VoiceCountMismatch);
    }
    let n = prev.len();
    let mut cells = Vec::with_capacity(n);
    for &from_pitch in &prev {
        let mut row = Vec::with_capacity(n);
        for &to_pitch in &next {
            let base = movement_pair_cost(from_pitch, to_pitch, config);
            let adjusted = if from_pitch == to_pitch {
                base.saturating_sub(config.common_tone_bonus)
            } else {
                base
            };
            row.push(adjusted);
        }
        cells.push(row);
    }
    Ok(MovementCostMatrix {
        rows: n,
        cols: n,
        cells,
    })
}

pub fn solve_min_cost_assignment(
    matrix: &MovementCostMatrix,
) -> Result<(Vec<usize>, u32), VoiceLeadingSpecError> {
    let n = matrix.rows;
    if n == 0 {
        return Err(VoiceLeadingSpecError::EmptyChord);
    }
    if n > MAX_VOICES {
        return Err(VoiceLeadingSpecError::TooManyVoices);
    }
    if matrix.cols != n || matrix.cells.len() != n {
        return Err(VoiceLeadingSpecError::VoiceCountMismatch);
    }
    for row in &matrix.cells {
        if row.len() != n {
            return Err(VoiceLeadingSpecError::VoiceCountMismatch);
        }
    }

    let mut used = [false; MAX_VOICES];
    let mut current = [0usize; MAX_VOICES];
    let mut best = [0usize; MAX_VOICES];
    let mut best_cost = u32::MAX;
    let mut found = false;

    assign_recursive(
        &matrix.cells,
        n,
        0,
        0,
        &mut used,
        &mut current,
        &mut best,
        &mut best_cost,
        &mut found,
    );

    if !found {
        return Err(VoiceLeadingSpecError::UnsatisfiableVoicing);
    }
    Ok((best[..n].to_vec(), best_cost))
}

#[allow(clippy::too_many_arguments)]
fn assign_recursive(
    cells: &[Vec<u32>],
    n: usize,
    row: usize,
    acc_cost: u32,
    used: &mut [bool; MAX_VOICES],
    current: &mut [usize; MAX_VOICES],
    best: &mut [usize; MAX_VOICES],
    best_cost: &mut u32,
    found: &mut bool,
) {
    if row == n {
        let should_update = !*found
            || acc_cost < *best_cost
            || (acc_cost == *best_cost && current[..n] < best[..n]);
        if should_update {
            *best_cost = acc_cost;
            best[..n].copy_from_slice(&current[..n]);
            *found = true;
        }
        return;
    }

    let Some(row_cells) = cells.get(row) else {
        return;
    };

    for col in 0..n {
        if used[col] {
            continue;
        }
        let Some(&cell_cost) = row_cells.get(col) else {
            continue;
        };
        let next_cost = acc_cost.saturating_add(cell_cost);
        if *found && next_cost > *best_cost {
            continue;
        }
        used[col] = true;
        current[row] = col;
        assign_recursive(
            cells,
            n,
            row + 1,
            next_cost,
            used,
            current,
            best,
            best_cost,
            found,
        );
        used[col] = false;
    }
}

pub fn classify_motion(
    prev_lower: u8,
    prev_upper: u8,
    next_lower: u8,
    next_upper: u8,
) -> Result<MotionType, VoiceLeadingSpecError> {
    validate_pitch(prev_lower)?;
    validate_pitch(prev_upper)?;
    validate_pitch(next_lower)?;
    validate_pitch(next_upper)?;
    let d_lower = i16::from(next_lower) - i16::from(prev_lower);
    let d_upper = i16::from(next_upper) - i16::from(prev_upper);
    if d_lower == 0 && d_upper == 0 {
        return Ok(MotionType::Static);
    }
    if d_lower == 0 || d_upper == 0 {
        return Ok(MotionType::Oblique);
    }
    if (d_lower > 0 && d_upper < 0) || (d_lower < 0 && d_upper > 0) {
        return Ok(MotionType::Contrary);
    }
    if d_lower == d_upper {
        return Ok(MotionType::Parallel);
    }
    Ok(MotionType::Similar)
}

pub fn detect_voice_leading_violations(
    previous: &[u8],
    next: &[u8],
    range: Option<PitchRange>,
) -> Result<Vec<VoiceViolation>, VoiceLeadingSpecError> {
    let prev = validate_chord(previous)?;
    let curr = validate_chord(next)?;
    if prev.len() != curr.len() {
        return Err(VoiceLeadingSpecError::VoiceCountMismatch);
    }
    let checked_range = match range {
        Some(r) => Some(PitchRange::new(r.min, r.max)?),
        None => None,
    };

    let mut violations = Vec::new();
    let n = prev.len();

    if let Some(r) = checked_range {
        for i in 0..n {
            if !r.contains(curr[i]) {
                violations.push(VoiceViolation {
                    kind: VoiceViolationKind::OutOfRange,
                    lower_voice: i,
                    upper_voice: i,
                    from_pair: (prev[i], prev[i]),
                    to_pair: (curr[i], curr[i]),
                });
            }
        }
    }

    for i in 0..n {
        for j in (i + 1)..n {
            if curr[i] > curr[j] {
                violations.push(VoiceViolation {
                    kind: VoiceViolationKind::VoiceCrossing,
                    lower_voice: i,
                    upper_voice: j,
                    from_pair: (prev[i], prev[j]),
                    to_pair: (curr[i], curr[j]),
                });
            }
            let motion = classify_motion(prev[i], prev[j], curr[i], curr[j])?;
            let same_direction = matches!(motion, MotionType::Parallel | MotionType::Similar);
            if !same_direction {
                continue;
            }
            let prev_interval = prev[i].abs_diff(prev[j]) % PITCH_CLASSES_PER_OCTAVE;
            let next_interval = curr[i].abs_diff(curr[j]) % PITCH_CLASSES_PER_OCTAVE;
            if prev_interval == PERFECT_FIFTH_SEMITONES && next_interval == PERFECT_FIFTH_SEMITONES
            {
                violations.push(VoiceViolation {
                    kind: VoiceViolationKind::ParallelFifth,
                    lower_voice: i,
                    upper_voice: j,
                    from_pair: (prev[i], prev[j]),
                    to_pair: (curr[i], curr[j]),
                });
            } else if prev_interval == 0 && next_interval == 0 {
                violations.push(VoiceViolation {
                    kind: VoiceViolationKind::ParallelOctave,
                    lower_voice: i,
                    upper_voice: j,
                    from_pair: (prev[i], prev[j]),
                    to_pair: (curr[i], curr[j]),
                });
            }
        }
    }

    Ok(violations)
}

fn violation_penalty_total(violations: &[VoiceViolation], config: &VoiceLeadingConfig) -> u32 {
    let mut total = 0u32;
    for violation in violations {
        let penalty = match violation.kind {
            VoiceViolationKind::VoiceCrossing => config.crossing_penalty,
            VoiceViolationKind::ParallelFifth => config.parallel_fifth_penalty,
            VoiceViolationKind::ParallelOctave => config.parallel_octave_penalty,
            VoiceViolationKind::OutOfRange => config.crossing_penalty,
        };
        total = total.saturating_add(penalty);
    }
    total
}

fn next_pitch_with_class_at_or_above(min_pitch: u8, target_pc: u8) -> Option<u8> {
    if min_pitch > MAX_MIDI_PITCH {
        return None;
    }
    let current_pc = min_pitch % PITCH_CLASSES_PER_OCTAVE;
    let delta = (target_pc + PITCH_CLASSES_PER_OCTAVE - current_pc) % PITCH_CLASSES_PER_OCTAVE;
    let candidate = min_pitch.checked_add(delta)?;
    if candidate <= MAX_MIDI_PITCH {
        Some(candidate)
    } else {
        None
    }
}

fn collect_inversion_voicings(ordered_pcs: &[u8], range: PitchRange) -> Vec<Vec<u8>> {
    let Some(&bass_pc) = ordered_pcs.first() else {
        return Vec::new();
    };
    let mut voicings = Vec::new();
    let mut start = next_pitch_with_class_at_or_above(range.min, bass_pc);
    while let Some(bass_pitch) = start {
        if bass_pitch > range.max {
            break;
        }
        let mut close_voicing = Vec::with_capacity(ordered_pcs.len());
        close_voicing.push(bass_pitch);
        let mut valid = true;
        let mut cursor = bass_pitch;
        for &pc in &ordered_pcs[1..] {
            let next_min = match cursor.checked_add(1) {
                Some(v) => v,
                None => {
                    valid = false;
                    break;
                }
            };
            match next_pitch_with_class_at_or_above(next_min, pc) {
                Some(p) if p <= range.max => {
                    close_voicing.push(p);
                    cursor = p;
                }
                _ => {
                    valid = false;
                    break;
                }
            }
        }
        if valid {
            voicings.push(close_voicing.clone());
            let mut variant_count = 0usize;
            for lift_idx in (1..close_voicing.len()).rev() {
                if variant_count >= MAX_OCTAVE_SPREAD_VARIANTS {
                    break;
                }
                if let Some(lifted) = close_voicing[lift_idx].checked_add(PITCH_CLASSES_PER_OCTAVE)
                {
                    if lifted <= range.max {
                        let mut spread = close_voicing.clone();
                        spread[lift_idx] = lifted;
                        spread.sort_unstable();
                        if spread.first() == Some(&bass_pitch) && !voicings.contains(&spread) {
                            voicings.push(spread);
                            variant_count += 1;
                        }
                    }
                }
            }
        }
        start = bass_pitch
            .checked_add(PITCH_CLASSES_PER_OCTAVE)
            .filter(|&p| p <= range.max);
    }
    voicings
}

fn total_abs_distance(deltas: &[i8]) -> u32 {
    let mut sum = 0u32;
    for &d in deltas {
        sum = sum.saturating_add(u32::from(d.unsigned_abs()));
    }
    sum
}

pub fn recommend_chord_inversions(
    previous: &[u8],
    target_pitch_classes: &[u8],
    range: PitchRange,
    config: &VoiceLeadingConfig,
) -> Result<VoiceLeadingReport, VoiceLeadingSpecError> {
    config.validate()?;
    let validated_range = PitchRange::new(range.min, range.max)?;
    let mut prev_sorted = validate_chord(previous)?;
    let pcs = validate_pitch_classes(target_pitch_classes)?;
    if prev_sorted.len() != pcs.len() {
        return Err(VoiceLeadingSpecError::VoiceCountMismatch);
    }
    if usize::from(validated_range.span()) + 1 < pcs.len() {
        return Err(VoiceLeadingSpecError::RangeTooNarrow);
    }
    prev_sorted.sort_unstable();

    let n = pcs.len();
    let mut candidates = Vec::new();
    let mut best_matrix: Option<MovementCostMatrix> = None;

    for inv in 0..n {
        let mut rotated = Vec::with_capacity(n);
        for offset in 0..n {
            rotated.push(pcs[(inv + offset) % n]);
        }
        let bass_pc = rotated[0];
        let voicings = collect_inversion_voicings(&rotated, validated_range);
        for pitches in voicings {
            let matrix = build_movement_cost_matrix(&prev_sorted, &pitches, config)?;
            let (indices, movement_cost) = solve_min_cost_assignment(&matrix)?;
            let mut target_pitches = Vec::with_capacity(n);
            let mut semitone_deltas = Vec::with_capacity(n);
            for (row_idx, &col_idx) in indices.iter().enumerate() {
                let to_pitch = pitches[col_idx];
                let delta = (i16::from(to_pitch) - i16::from(prev_sorted[row_idx])) as i8;
                target_pitches.push(to_pitch);
                semitone_deltas.push(delta);
            }
            let violations = detect_voice_leading_violations(
                &prev_sorted,
                &target_pitches,
                Some(validated_range),
            )?;
            let violation_penalty = violation_penalty_total(&violations, config);
            let total_score = movement_cost.saturating_add(violation_penalty);
            let candidate = VoicingCandidate {
                inversion: inv,
                bass_pitch_class: bass_pc,
                pitches,
                assignment: VoiceAssignment {
                    target_indices: indices,
                    target_pitches,
                    semitone_deltas,
                    total_cost: movement_cost,
                },
                movement_cost,
                violation_penalty,
                violations,
                total_score,
            };
            candidates.push(candidate);
            if best_matrix.is_none() {
                best_matrix = Some(matrix);
            }
        }
    }

    if candidates.is_empty() {
        return Err(VoiceLeadingSpecError::UnsatisfiableVoicing);
    }

    candidates.sort_by(|a, b| {
        a.total_score
            .cmp(&b.total_score)
            .then_with(|| a.violations.len().cmp(&b.violations.len()))
            .then_with(|| {
                total_abs_distance(&a.assignment.semitone_deltas)
                    .cmp(&total_abs_distance(&b.assignment.semitone_deltas))
            })
            .then_with(|| a.inversion.cmp(&b.inversion))
            .then_with(|| a.pitches.cmp(&b.pitches))
    });

    let mut deduped: Vec<VoicingCandidate> = Vec::with_capacity(candidates.len());
    let mut seen_pitches: BTreeSet<Vec<u8>> = BTreeSet::new();
    for candidate in candidates {
        if seen_pitches.insert(candidate.pitches.clone()) {
            deduped.push(candidate);
        }
    }

    let mut iter = deduped.into_iter();
    let best = match iter.next() {
        Some(item) => item,
        None => return Err(VoiceLeadingSpecError::UnsatisfiableVoicing),
    };
    let alternatives: Vec<VoicingCandidate> =
        iter.take(config.max_candidates.saturating_sub(1)).collect();
    let cost_matrix = build_movement_cost_matrix(&prev_sorted, &best.pitches, config)?;

    Ok(VoiceLeadingReport {
        previous: prev_sorted,
        best,
        alternatives,
        cost_matrix,
    })
}

#[cfg(test)]
mod tests;
