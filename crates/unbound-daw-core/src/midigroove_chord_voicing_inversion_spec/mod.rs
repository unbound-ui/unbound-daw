use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoicingError {
    EmptyChord,
    InvalidMidiNote {
        note: u8,
    },
    InvalidPitchClass {
        pitch_class: u8,
    },
    InvalidInversion {
        inversion: usize,
        voice_count: usize,
    },
    InsufficientVoicesForDrop {
        required: usize,
        actual: usize,
    },
    VoiceCountMismatch {
        from: usize,
        to: usize,
    },
    InvalidRegisterBounds {
        min_note: u8,
        max_note: u8,
    },
    NoteOutOfRegister {
        note: u8,
        min_note: u8,
        max_note: u8,
    },
    PitchOverflow {
        note: i16,
    },
    DuplicatePitchClassInCloseVoicing {
        pitch_class: u8,
    },
    NonMonotonicVoicing,
    NoValidCandidateInRegister,
    EmptyAllowedLayouts,
}

impl fmt::Display for VoicingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChord => write!(f, "和弦音符列表不能为空"),
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音符编号 {note} 超出有效范围（0..=127）")
            }
            Self::InvalidPitchClass { pitch_class } => {
                write!(f, "音级编号 {pitch_class} 超出有效范围（0..=11）")
            }
            Self::InvalidInversion {
                inversion,
                voice_count,
            } => write!(
                f,
                "转位阶数 {inversion} 超出和弦声部数量范围（声部数 {voice_count}）"
            ),
            Self::InsufficientVoicesForDrop { required, actual } => {
                write!(
                    f,
                    "声部数量不足以执行 Drop 排列（需要 {required}，实际 {actual}）"
                )
            }
            Self::VoiceCountMismatch { from, to } => {
                write!(
                    f,
                    "前后和弦声部数量不一致（源 {from}，目标 {to}），无法逐声部配对"
                )
            }
            Self::InvalidRegisterBounds { min_note, max_note } => {
                write!(f, "音域上下界配置无效（下界 {min_note}，上界 {max_note}）")
            }
            Self::NoteOutOfRegister {
                note,
                min_note,
                max_note,
            } => write!(
                f,
                "和弦音符 {note} 超出指定音域范围（{min_note}..={max_note}）"
            ),
            Self::PitchOverflow { note } => {
                write!(f, "移调或转位后的音高 {note} 超出 MIDI 有效范围（0..=127）")
            }
            Self::DuplicatePitchClassInCloseVoicing { pitch_class } => {
                write!(f, "密集排列中存在重复音级 {pitch_class}")
            }
            Self::NonMonotonicVoicing => write!(f, "和弦声部未按从低到高严格递增排列"),
            Self::NoValidCandidateInRegister => {
                write!(f, "在指定音域与声部约束下未找到可用的目标和弦排列")
            }
            Self::EmptyAllowedLayouts => write!(f, "允许的和弦排列方式列表不能为空"),
        }
    }
}

impl std::error::Error for VoicingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegisterBounds {
    pub min_note: u8,
    pub max_note: u8,
}

impl RegisterBounds {
    pub fn new(min_note: u8, max_note: u8) -> Result<Self, VoicingError> {
        if min_note > 127 || max_note > 127 || min_note > max_note {
            return Err(VoicingError::InvalidRegisterBounds { min_note, max_note });
        }
        Ok(Self { min_note, max_note })
    }

    pub fn contains(self, note: u8) -> bool {
        note >= self.min_note && note <= self.max_note
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoicingLayout {
    Close,
    Drop2,
    Drop3,
    Drop2And4,
    Open,
}

impl VoicingLayout {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Close => "密集排列",
            Self::Drop2 => "Drop-2 开放排列",
            Self::Drop3 => "Drop-3 开放排列",
            Self::Drop2And4 => "Drop-2&4 开放排列",
            Self::Open => "交替开放排列",
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Close => 0,
            Self::Drop2 => 1,
            Self::Drop3 => 2,
            Self::Drop2And4 => 3,
            Self::Open => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InversionKind {
    Root,
    First,
    Second,
    Third,
    Nth(usize),
}

impl InversionKind {
    pub fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Root,
            1 => Self::First,
            2 => Self::Second,
            3 => Self::Third,
            other => Self::Nth(other),
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Root => 0,
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
            Self::Nth(n) => n,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChordVoicing {
    notes: Vec<u8>,
}

impl ChordVoicing {
    pub fn new(notes: Vec<u8>) -> Result<Self, VoicingError> {
        if notes.is_empty() {
            return Err(VoicingError::EmptyChord);
        }
        for &note in &notes {
            if note > 127 {
                return Err(VoicingError::InvalidMidiNote { note });
            }
        }
        for pair in notes.windows(2) {
            if pair[0] >= pair[1] {
                return Err(VoicingError::NonMonotonicVoicing);
            }
        }
        Ok(Self { notes })
    }

    pub fn from_unsorted(mut notes: Vec<u8>) -> Result<Self, VoicingError> {
        if notes.is_empty() {
            return Err(VoicingError::EmptyChord);
        }
        for &note in &notes {
            if note > 127 {
                return Err(VoicingError::InvalidMidiNote { note });
            }
        }
        notes.sort_unstable();
        Self::new(notes)
    }

    pub fn notes(&self) -> &[u8] {
        &self.notes
    }

    pub fn voice_count(&self) -> usize {
        self.notes.len()
    }

    pub fn bass(&self) -> Option<u8> {
        self.notes.first().copied()
    }

    pub fn soprano(&self) -> Option<u8> {
        self.notes.last().copied()
    }

    pub fn span_semitones(&self) -> u8 {
        match (self.bass(), self.soprano()) {
            (Some(low), Some(high)) => high.saturating_sub(low),
            _ => 0,
        }
    }

    pub fn is_close_position(&self) -> bool {
        self.span_semitones() < 12
    }

    pub fn pitch_classes(&self) -> BTreeSet<u8> {
        self.notes.iter().map(|n| n % 12).collect()
    }

    pub fn pitch_class_counts(&self) -> BTreeMap<u8, usize> {
        let mut counts = BTreeMap::new();
        for &note in &self.notes {
            *counts.entry(note % 12).or_insert(0) += 1;
        }
        counts
    }

    pub fn is_within_register(&self, bounds: RegisterBounds) -> bool {
        self.notes.iter().all(|&n| bounds.contains(n))
    }

    pub fn validate_register(&self, bounds: RegisterBounds) -> Result<(), VoicingError> {
        for &note in &self.notes {
            if !bounds.contains(note) {
                return Err(VoicingError::NoteOutOfRegister {
                    note,
                    min_note: bounds.min_note,
                    max_note: bounds.max_note,
                });
            }
        }
        Ok(())
    }

    pub fn transpose(&self, semitones: i16) -> Result<Self, VoicingError> {
        let mut shifted = Vec::with_capacity(self.notes.len());
        for &note in &self.notes {
            let next = i16::from(note) + semitones;
            if !(0..=127).contains(&next) {
                return Err(VoicingError::PitchOverflow { note: next });
            }
            shifted.push(next as u8);
        }
        Self::new(shifted)
    }
}

pub fn normalize_to_close_voicing(
    pitch_classes: &[u8],
    base_octave: u8,
) -> Result<ChordVoicing, VoicingError> {
    if pitch_classes.is_empty() {
        return Err(VoicingError::EmptyChord);
    }
    let mut seen = BTreeSet::new();
    let mut notes = Vec::with_capacity(pitch_classes.len());
    let mut prev: Option<i16> = None;

    for &pc in pitch_classes {
        if pc > 11 {
            return Err(VoicingError::InvalidPitchClass { pitch_class: pc });
        }
        if !seen.insert(pc) {
            return Err(VoicingError::DuplicatePitchClassInCloseVoicing { pitch_class: pc });
        }
        let mut candidate = i16::from(base_octave) * 12 + i16::from(pc);
        if let Some(prev_note) = prev {
            while candidate <= prev_note {
                candidate += 12;
            }
        }
        if !(0..=127).contains(&candidate) {
            return Err(VoicingError::PitchOverflow { note: candidate });
        }
        notes.push(candidate as u8);
        prev = Some(candidate);
    }

    ChordVoicing::new(notes)
}

pub fn invert_to(voicing: &ChordVoicing, inversion: usize) -> Result<ChordVoicing, VoicingError> {
    let count = voicing.voice_count();
    if inversion >= count {
        return Err(VoicingError::InvalidInversion {
            inversion,
            voice_count: count,
        });
    }
    invert_up(voicing, inversion)
}

pub fn invert_up(voicing: &ChordVoicing, steps: usize) -> Result<ChordVoicing, VoicingError> {
    let mut notes: Vec<i16> = voicing.notes().iter().map(|&n| i16::from(n)).collect();
    for _ in 0..steps {
        let lowest = notes.remove(0);
        let mut raised = lowest + 12;
        if let Some(&highest) = notes.last() {
            while raised <= highest {
                raised += 12;
            }
        }
        if !(0..=127).contains(&raised) {
            return Err(VoicingError::PitchOverflow { note: raised });
        }
        notes.push(raised);
    }
    let converted = notes.into_iter().map(|n| n as u8).collect();
    ChordVoicing::new(converted)
}

pub fn invert_down(voicing: &ChordVoicing, steps: usize) -> Result<ChordVoicing, VoicingError> {
    let mut notes: Vec<i16> = voicing.notes().iter().map(|&n| i16::from(n)).collect();
    for _ in 0..steps {
        let highest = match notes.pop() {
            Some(v) => v,
            None => return Err(VoicingError::EmptyChord),
        };
        let mut lowered = highest - 12;
        if let Some(&lowest) = notes.first() {
            while lowered >= lowest {
                lowered -= 12;
            }
        }
        if !(0..=127).contains(&lowered) {
            return Err(VoicingError::PitchOverflow { note: lowered });
        }
        notes.insert(0, lowered);
    }
    let converted = notes.into_iter().map(|n| n as u8).collect();
    ChordVoicing::new(converted)
}

fn drop_voice_from_top(notes: &mut [i16], offset_from_top: usize) -> Result<(), VoicingError> {
    let len = notes.len();
    let idx = len - offset_from_top;
    let next = notes[idx] - 12;
    if !(0..=127).contains(&next) {
        return Err(VoicingError::PitchOverflow { note: next });
    }
    notes[idx] = next;
    Ok(())
}

pub fn apply_drop_voicing(
    voicing: &ChordVoicing,
    layout: VoicingLayout,
) -> Result<ChordVoicing, VoicingError> {
    let count = voicing.voice_count();
    let mut notes: Vec<i16> = voicing.notes().iter().map(|&n| i16::from(n)).collect();

    match layout {
        VoicingLayout::Close => {}
        VoicingLayout::Drop2 => {
            if count < 3 {
                return Err(VoicingError::InsufficientVoicesForDrop {
                    required: 3,
                    actual: count,
                });
            }
            drop_voice_from_top(&mut notes, 2)?;
        }
        VoicingLayout::Drop3 => {
            if count < 4 {
                return Err(VoicingError::InsufficientVoicesForDrop {
                    required: 4,
                    actual: count,
                });
            }
            drop_voice_from_top(&mut notes, 3)?;
        }
        VoicingLayout::Drop2And4 => {
            if count < 4 {
                return Err(VoicingError::InsufficientVoicesForDrop {
                    required: 4,
                    actual: count,
                });
            }
            drop_voice_from_top(&mut notes, 2)?;
            drop_voice_from_top(&mut notes, 4)?;
        }
        VoicingLayout::Open => {
            if count < 3 {
                return Err(VoicingError::InsufficientVoicesForDrop {
                    required: 3,
                    actual: count,
                });
            }
            let mut offset = 2;
            while offset <= count {
                drop_voice_from_top(&mut notes, offset)?;
                offset += 2;
            }
        }
    }

    let converted = notes.into_iter().map(|n| n as u8).collect();
    ChordVoicing::from_unsorted(converted)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceMovement {
    pub voice_index: usize,
    pub from_note: u8,
    pub to_note: u8,
    pub delta: i16,
    pub abs_distance: u16,
    pub is_common_tone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingPlan {
    pub source: ChordVoicing,
    pub target: ChordVoicing,
    pub layout: VoicingLayout,
    pub inversion_index: usize,
    pub movements: Vec<VoiceMovement>,
    pub total_distance: u32,
    pub max_single_leap: u16,
    pub common_tone_count: usize,
    pub contrary_motion_pairs: usize,
    pub parallel_fifth_count: usize,
    pub parallel_octave_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingConfig {
    pub register: RegisterBounds,
    pub allowed_layouts: Vec<VoicingLayout>,
    pub max_single_leap: Option<u16>,
    pub prefer_common_tones: bool,
    pub penalize_parallel_fifths: bool,
}

impl VoiceLeadingConfig {
    pub fn default_keyboard() -> Self {
        Self {
            register: RegisterBounds {
                min_note: 36,
                max_note: 84,
            },
            allowed_layouts: vec![
                VoicingLayout::Close,
                VoicingLayout::Drop2,
                VoicingLayout::Drop3,
                VoicingLayout::Drop2And4,
            ],
            max_single_leap: Some(12),
            prefer_common_tones: true,
            penalize_parallel_fifths: true,
        }
    }

    pub fn validate(&self) -> Result<(), VoicingError> {
        let _ = RegisterBounds::new(self.register.min_note, self.register.max_note)?;
        if self.allowed_layouts.is_empty() {
            return Err(VoicingError::EmptyAllowedLayouts);
        }
        Ok(())
    }
}

pub fn compute_voice_movement(
    source: &ChordVoicing,
    target: &ChordVoicing,
    layout: VoicingLayout,
    inversion_index: usize,
) -> Result<VoiceLeadingPlan, VoicingError> {
    if source.voice_count() != target.voice_count() {
        return Err(VoicingError::VoiceCountMismatch {
            from: source.voice_count(),
            to: target.voice_count(),
        });
    }

    let count = source.voice_count();
    let mut movements = Vec::with_capacity(count);
    let mut total_distance: u32 = 0;
    let mut max_single_leap: u16 = 0;
    let mut common_tone_count: usize = 0;

    for i in 0..count {
        let from_note = source.notes()[i];
        let to_note = target.notes()[i];
        let delta = i16::from(to_note) - i16::from(from_note);
        let abs_distance = delta.unsigned_abs();
        let is_common_tone = abs_distance == 0;
        total_distance += u32::from(abs_distance);
        if abs_distance > max_single_leap {
            max_single_leap = abs_distance;
        }
        if is_common_tone {
            common_tone_count += 1;
        }
        movements.push(VoiceMovement {
            voice_index: i,
            from_note,
            to_note,
            delta,
            abs_distance,
            is_common_tone,
        });
    }

    let mut contrary_motion_pairs = 0;
    let mut parallel_fifth_count = 0;
    let mut parallel_octave_count = 0;

    for i in 0..count {
        for j in (i + 1)..count {
            let di = movements[i].delta;
            let dj = movements[j].delta;
            if (di > 0 && dj < 0) || (di < 0 && dj > 0) {
                contrary_motion_pairs += 1;
            }
            let same_direction = (di > 0 && dj > 0) || (di < 0 && dj < 0);
            if same_direction {
                let prev_interval = (movements[j]
                    .from_note
                    .saturating_sub(movements[i].from_note))
                    % 12;
                let next_interval =
                    (movements[j].to_note.saturating_sub(movements[i].to_note)) % 12;
                if prev_interval == 7 && next_interval == 7 {
                    parallel_fifth_count += 1;
                }
                if prev_interval == 0 && next_interval == 0 {
                    parallel_octave_count += 1;
                }
            }
        }
    }

    Ok(VoiceLeadingPlan {
        source: source.clone(),
        target: target.clone(),
        layout,
        inversion_index,
        movements,
        total_distance,
        max_single_leap,
        common_tone_count,
        contrary_motion_pairs,
        parallel_fifth_count,
        parallel_octave_count,
    })
}

fn candidate_sort_key(
    plan: &VoiceLeadingPlan,
    config: &VoiceLeadingConfig,
) -> (u32, u16, usize, usize, u8, u8) {
    let penalty = if config.penalize_parallel_fifths {
        (plan.parallel_fifth_count as u32) * 3 + (plan.parallel_octave_count as u32) * 3
    } else {
        0
    };
    let common_bonus_key = if config.prefer_common_tones {
        plan.source
            .voice_count()
            .saturating_sub(plan.common_tone_count)
    } else {
        0
    };
    let bass = plan.target.bass().unwrap_or(0);
    (
        plan.total_distance + penalty,
        plan.max_single_leap,
        common_bonus_key,
        plan.inversion_index,
        plan.layout.rank(),
        bass,
    )
}

pub fn find_optimal_voice_leading(
    source: &ChordVoicing,
    target_pitch_classes: &[u8],
    config: &VoiceLeadingConfig,
) -> Result<VoiceLeadingPlan, VoicingError> {
    config.validate()?;
    if target_pitch_classes.len() != source.voice_count() {
        return Err(VoicingError::VoiceCountMismatch {
            from: source.voice_count(),
            to: target_pitch_classes.len(),
        });
    }

    let base_close = normalize_to_close_voicing(target_pitch_classes, 0)?;
    let voice_count = base_close.voice_count();
    let mut best_plan: Option<VoiceLeadingPlan> = None;

    for inversion in 0..voice_count {
        let inverted = match invert_to(&base_close, inversion) {
            Ok(v) => v,
            Err(_) => continue,
        };
        for &layout in &config.allowed_layouts {
            let shaped = match apply_drop_voicing(&inverted, layout) {
                Ok(v) => v,
                Err(_) => continue,
            };
            let min_shift_base =
                i16::from(config.register.min_note) - i16::from(shaped.bass().unwrap_or(0));
            let max_shift_base =
                i16::from(config.register.max_note) - i16::from(shaped.soprano().unwrap_or(0));
            let start_oct = min_shift_base.div_euclid(12);
            let end_oct = max_shift_base.div_euclid(12);

            for oct in start_oct..=(end_oct + 1) {
                let candidate = match shaped.transpose(oct * 12) {
                    Ok(v) => v,
                    Err(_) => continue,
                };
                if !candidate.is_within_register(config.register) {
                    continue;
                }
                let plan = compute_voice_movement(source, &candidate, layout, inversion)?;
                if let Some(limit) = config.max_single_leap
                    && plan.max_single_leap > limit
                {
                    continue;
                }
                match &best_plan {
                    None => best_plan = Some(plan),
                    Some(current) => {
                        if candidate_sort_key(&plan, config) < candidate_sort_key(current, config) {
                            best_plan = Some(plan);
                        }
                    }
                }
            }
        }
    }

    best_plan.ok_or(VoicingError::NoValidCandidateInRegister)
}

pub fn build_progression_voicings(
    initial: &ChordVoicing,
    chord_sequence: &[Vec<u8>],
    config: &VoiceLeadingConfig,
) -> Result<Vec<VoiceLeadingPlan>, VoicingError> {
    config.validate()?;
    let mut current = initial.clone();
    let mut plans = Vec::with_capacity(chord_sequence.len());
    for target_pcs in chord_sequence {
        let plan = find_optimal_voice_leading(&current, target_pcs, config)?;
        current = plan.target.clone();
        plans.push(plan);
    }
    Ok(plans)
}

pub fn summarize_voicing_metrics(plans: &[VoiceLeadingPlan]) -> BTreeMap<String, u32> {
    let mut metrics = BTreeMap::new();
    let total_distance: u32 = plans.iter().map(|p| p.total_distance).sum();
    let max_single_leap: u32 = plans
        .iter()
        .map(|p| u32::from(p.max_single_leap))
        .max()
        .unwrap_or(0);
    let total_common_tones: u32 = plans.iter().map(|p| p.common_tone_count as u32).sum();
    let total_parallel_fifths: u32 = plans.iter().map(|p| p.parallel_fifth_count as u32).sum();
    let total_parallel_octaves: u32 = plans.iter().map(|p| p.parallel_octave_count as u32).sum();

    metrics.insert("transition_count".to_string(), plans.len() as u32);
    metrics.insert("total_distance".to_string(), total_distance);
    metrics.insert("max_single_leap".to_string(), max_single_leap);
    metrics.insert("total_common_tones".to_string(), total_common_tones);
    metrics.insert("total_parallel_fifths".to_string(), total_parallel_fifths);
    metrics.insert("total_parallel_octaves".to_string(), total_parallel_octaves);
    metrics
}

#[cfg(test)]
mod tests;
