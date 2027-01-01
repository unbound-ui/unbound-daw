use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

const MAX_MIDI_PITCH: u8 = 127;
const MAX_PITCH_CLASS: u8 = 11;
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChordVoiceError {
    InvalidPitch(u8),
    InvalidPitchClass(u8),
    InvalidPitchRange { min: u8, max: u8 },
    EmptyChordNotes,
    UnsupportedInversion { inversion: u8, max: u8 },
    VoiceCountMismatch { prev_len: usize, next_len: usize },
    VoiceRangeTooNarrow { min: u8, max: u8, required: usize },
    InvalidScoreWeight(&'static str),
    InvalidPenaltyValue(String),
    EmptyProgression,
}

impl ChordVoiceError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPitch(pitch) => {
                format!("音高编号 {pitch} 超出合法范围（0..=127）")
            }
            Self::InvalidPitchClass(pc) => {
                format!("音级编号 {pc} 超出合法范围（0..=11）")
            }
            Self::InvalidPitchRange { min, max } => {
                format!("音域上下界非法：最低音 {min}、最高音 {max}")
            }
            Self::EmptyChordNotes => String::from("和弦音符列表不能为空"),
            Self::UnsupportedInversion { inversion, max } => {
                format!("不支持的转位阶数 {inversion}，当前和弦最大允许 {max}")
            }
            Self::VoiceCountMismatch { prev_len, next_len } => {
                format!("相邻和弦声部数量不一致：前和弦 {prev_len} 个，后和弦 {next_len} 个")
            }
            Self::VoiceRangeTooNarrow { min, max, required } => {
                format!("音域 [{min}, {max}] 过窄，无法容纳 {required} 个声部")
            }
            Self::InvalidScoreWeight(name) => {
                format!("评分权重参数「{name}」非法，必须为有限非负数")
            }
            Self::InvalidPenaltyValue(detail) => {
                format!("惩罚系数非法：{detail}")
            }
            Self::EmptyProgression => String::from("和弦进行列表不能为空"),
        }
    }
}

impl fmt::Display for ChordVoiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for ChordVoiceError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    MajorTriad,
    MinorTriad,
    DiminishedTriad,
    AugmentedTriad,
    Sus2Triad,
    Sus4Triad,
    MajorSeventh,
    MinorSeventh,
    DominantSeventh,
    HalfDiminishedSeventh,
    DiminishedSeventh,
    MinorMajorSeventh,
}

impl ChordQuality {
    pub fn intervals(&self) -> Vec<u8> {
        match self {
            Self::MajorTriad => vec![0, 4, 7],
            Self::MinorTriad => vec![0, 3, 7],
            Self::DiminishedTriad => vec![0, 3, 6],
            Self::AugmentedTriad => vec![0, 4, 8],
            Self::Sus2Triad => vec![0, 2, 7],
            Self::Sus4Triad => vec![0, 5, 7],
            Self::MajorSeventh => vec![0, 4, 7, 11],
            Self::MinorSeventh => vec![0, 3, 7, 10],
            Self::DominantSeventh => vec![0, 4, 7, 10],
            Self::HalfDiminishedSeventh => vec![0, 3, 6, 10],
            Self::DiminishedSeventh => vec![0, 3, 6, 9],
            Self::MinorMajorSeventh => vec![0, 3, 7, 11],
        }
    }

    pub fn is_seventh(&self) -> bool {
        matches!(
            self,
            Self::MajorSeventh
                | Self::MinorSeventh
                | Self::DominantSeventh
                | Self::HalfDiminishedSeventh
                | Self::DiminishedSeventh
                | Self::MinorMajorSeventh
        )
    }

    pub fn voice_count(&self) -> usize {
        if self.is_seventh() { 4 } else { 3 }
    }

    pub fn max_inversion(&self) -> u8 {
        if self.is_seventh() { 3 } else { 2 }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::MajorTriad => "大三和弦",
            Self::MinorTriad => "小三和弦",
            Self::DiminishedTriad => "减三和弦",
            Self::AugmentedTriad => "增三和弦",
            Self::Sus2Triad => "挂二三和弦",
            Self::Sus4Triad => "挂四三和弦",
            Self::MajorSeventh => "大七和弦",
            Self::MinorSeventh => "小七和弦",
            Self::DominantSeventh => "属七和弦",
            Self::HalfDiminishedSeventh => "半减七和弦",
            Self::DiminishedSeventh => "减七和弦",
            Self::MinorMajorSeventh => "小大七和弦",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Inversion {
    Root,
    First,
    Second,
    Third,
}

impl Inversion {
    pub fn from_index(index: u8) -> Result<Self, ChordVoiceError> {
        match index {
            0 => Ok(Self::Root),
            1 => Ok(Self::First),
            2 => Ok(Self::Second),
            3 => Ok(Self::Third),
            other => Err(ChordVoiceError::UnsupportedInversion {
                inversion: other,
                max: 3,
            }),
        }
    }

    pub fn index(&self) -> u8 {
        match self {
            Self::Root => 0,
            Self::First => 1,
            Self::Second => 2,
            Self::Third => 3,
        }
    }

    pub fn validate_for(&self, quality: ChordQuality) -> Result<(), ChordVoiceError> {
        let max = quality.max_inversion();
        let idx = self.index();
        if idx > max {
            return Err(ChordVoiceError::UnsupportedInversion {
                inversion: idx,
                max,
            });
        }
        Ok(())
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Root => "原位",
            Self::First => "第一转位",
            Self::Second => "第二转位",
            Self::Third => "第三转位",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchRange {
    pub min_pitch: u8,
    pub max_pitch: u8,
}

impl PitchRange {
    pub fn new(min_pitch: u8, max_pitch: u8) -> Result<Self, ChordVoiceError> {
        if min_pitch > MAX_MIDI_PITCH {
            return Err(ChordVoiceError::InvalidPitch(min_pitch));
        }
        if max_pitch > MAX_MIDI_PITCH {
            return Err(ChordVoiceError::InvalidPitch(max_pitch));
        }
        if min_pitch > max_pitch {
            return Err(ChordVoiceError::InvalidPitchRange {
                min: min_pitch,
                max: max_pitch,
            });
        }
        Ok(Self {
            min_pitch,
            max_pitch,
        })
    }

    pub fn contains(&self, pitch: u8) -> bool {
        pitch >= self.min_pitch && pitch <= self.max_pitch
    }

    pub fn clamp_pitch(&self, pitch: u8) -> u8 {
        let clamped = if pitch > MAX_MIDI_PITCH {
            MAX_MIDI_PITCH
        } else {
            pitch
        };
        clamped.clamp(self.min_pitch, self.max_pitch)
    }

    pub fn fold_pitch(&self, pitch: u8) -> u8 {
        let mut val = i16::from(pitch.min(MAX_MIDI_PITCH));
        let lo = i16::from(self.min_pitch);
        let hi = i16::from(self.max_pitch);
        if hi - lo < 11 {
            return self.clamp_pitch(pitch);
        }
        while val < lo {
            val += 12;
        }
        while val > hi {
            val -= 12;
        }
        if val < lo || val > hi {
            return self.clamp_pitch(pitch);
        }
        val as u8
    }

    pub fn clamp_voicing(&self, pitches: &[u8]) -> Result<Vec<u8>, ChordVoiceError> {
        if pitches.is_empty() {
            return Err(ChordVoiceError::EmptyChordNotes);
        }
        let mut out = Vec::with_capacity(pitches.len());
        for &pitch in pitches {
            if pitch > MAX_MIDI_PITCH {
                return Err(ChordVoiceError::InvalidPitch(pitch));
            }
            out.push(self.clamp_pitch(pitch));
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordSpec {
    pub root_pc: u8,
    pub quality: ChordQuality,
}

impl ChordSpec {
    pub fn new(root_pc: u8, quality: ChordQuality) -> Result<Self, ChordVoiceError> {
        if root_pc > MAX_PITCH_CLASS {
            return Err(ChordVoiceError::InvalidPitchClass(root_pc));
        }
        Ok(Self { root_pc, quality })
    }

    pub fn pitch_classes(&self) -> Vec<u8> {
        self.quality
            .intervals()
            .into_iter()
            .map(|iv| (self.root_pc + iv) % 12)
            .collect()
    }

    pub fn build_inversion_voicing(
        &self,
        inversion: Inversion,
        base_octave: u8,
    ) -> Result<InversionVoicing, ChordVoiceError> {
        inversion.validate_for(self.quality)?;
        let intervals = self.quality.intervals();
        let inv = inversion.index() as usize;
        let base_note = i16::from(base_octave) * 12 + i16::from(self.root_pc);
        let mut pitches = Vec::with_capacity(intervals.len());
        for offset in 0..intervals.len() {
            let idx = (inv + offset) % intervals.len();
            let mut note = base_note + i16::from(intervals[idx]);
            if offset > 0 {
                let prev = i16::from(pitches[offset - 1]);
                while note <= prev {
                    note += 12;
                }
            }
            if note < 0 || note > i16::from(MAX_MIDI_PITCH) {
                let clamped = note.clamp(0, i16::from(MAX_MIDI_PITCH)) as u8;
                pitches.push(clamped);
            } else {
                pitches.push(note as u8);
            }
        }
        let bass_pc = pitches[0] % 12;
        Ok(InversionVoicing {
            inversion,
            bass_pc,
            pitches,
            clamped: false,
        })
    }

    pub fn enumerate_inversions(
        &self,
        base_octave: u8,
    ) -> Result<Vec<InversionVoicing>, ChordVoiceError> {
        let max_inv = self.quality.max_inversion();
        let mut out = Vec::with_capacity(usize::from(max_inv) + 1);
        for idx in 0..=max_inv {
            let inv = Inversion::from_index(idx)?;
            out.push(self.build_inversion_voicing(inv, base_octave)?);
        }
        Ok(out)
    }

    pub fn enumerate_inversions_in_range(
        &self,
        range: PitchRange,
    ) -> Result<Vec<InversionVoicing>, ChordVoiceError> {
        let max_inv = self.quality.max_inversion();
        let mut out = Vec::with_capacity(usize::from(max_inv) + 1);
        let center = (i16::from(range.min_pitch) + i16::from(range.max_pitch)) / 2;
        let base_octave = ((center / 12) - 1).clamp(0, 9) as u8;
        for idx in 0..=max_inv {
            let inv = Inversion::from_index(idx)?;
            let raw = self.build_inversion_voicing(inv, base_octave)?;
            let mut clamped_flag = false;
            let mut fitted = Vec::with_capacity(raw.pitches.len());
            for &pitch in &raw.pitches {
                let p = if range.contains(pitch) {
                    pitch
                } else {
                    clamped_flag = true;
                    range.fold_pitch(pitch)
                };
                fitted.push(p);
            }
            fitted.sort_unstable();
            let bass_pc = raw.bass_pc;
            out.push(InversionVoicing {
                inversion: inv,
                bass_pc,
                pitches: fitted,
                clamped: clamped_flag,
            });
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InversionVoicing {
    pub inversion: Inversion,
    pub bass_pc: u8,
    pub pitches: Vec<u8>,
    pub clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelViolationKind {
    ParallelFifth,
    ParallelOctave,
}

impl ParallelViolationKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ParallelFifth => "平行五度",
            Self::ParallelOctave => "平行八度",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParallelViolation {
    pub kind: ParallelViolationKind,
    pub lower_voice: usize,
    pub upper_voice: usize,
    pub prev_pair: (u8, u8),
    pub next_pair: (u8, u8),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VoiceLeadingPolicy {
    pub range: PitchRange,
    pub step_cost_weight: f64,
    pub leap_penalty_threshold: u8,
    pub leap_penalty_weight: f64,
    pub parallel_fifth_penalty: f64,
    pub parallel_octave_penalty: f64,
    pub common_tone_bonus: f64,
    pub allow_voice_crossing: bool,
    pub crossing_penalty: f64,
}

impl VoiceLeadingPolicy {
    pub fn default_balanced() -> Self {
        Self {
            range: PitchRange {
                min_pitch: 48,
                max_pitch: 84,
            },
            step_cost_weight: 1.0,
            leap_penalty_threshold: 4,
            leap_penalty_weight: 2.0,
            parallel_fifth_penalty: 18.0,
            parallel_octave_penalty: 24.0,
            common_tone_bonus: 1.5,
            allow_voice_crossing: false,
            crossing_penalty: 12.0,
        }
    }

    pub fn validate(&self) -> Result<(), ChordVoiceError> {
        let _ = PitchRange::new(self.range.min_pitch, self.range.max_pitch)?;
        if !self.step_cost_weight.is_finite() || self.step_cost_weight < 0.0 {
            return Err(ChordVoiceError::InvalidScoreWeight("step_cost_weight"));
        }
        if !self.leap_penalty_weight.is_finite() || self.leap_penalty_weight < 0.0 {
            return Err(ChordVoiceError::InvalidScoreWeight("leap_penalty_weight"));
        }
        if !self.parallel_fifth_penalty.is_finite() || self.parallel_fifth_penalty < 0.0 {
            return Err(ChordVoiceError::InvalidPenaltyValue(String::from(
                "平行五度惩罚必须为有限非负数",
            )));
        }
        if !self.parallel_octave_penalty.is_finite() || self.parallel_octave_penalty < 0.0 {
            return Err(ChordVoiceError::InvalidPenaltyValue(String::from(
                "平行八度惩罚必须为有限非负数",
            )));
        }
        if !self.common_tone_bonus.is_finite() || self.common_tone_bonus < 0.0 {
            return Err(ChordVoiceError::InvalidScoreWeight("common_tone_bonus"));
        }
        if !self.crossing_penalty.is_finite() || self.crossing_penalty < 0.0 {
            return Err(ChordVoiceError::InvalidPenaltyValue(String::from(
                "声部交叉惩罚必须为有限非负数",
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceLeadingMove {
    pub voice_index: usize,
    pub from_pitch: u8,
    pub to_pitch: u8,
    pub semitone_delta: i16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceLeadingEvaluation {
    pub prev_voicing: Vec<u8>,
    pub next_voicing: Vec<u8>,
    pub target_inversion: Inversion,
    pub moves: Vec<VoiceLeadingMove>,
    pub total_distance: u32,
    pub max_leap: u8,
    pub common_tones: usize,
    pub crossing_count: usize,
    pub parallel_violations: Vec<ParallelViolation>,
    pub total_cost: f64,
    pub score: f64,
    pub digest: u64,
}

fn validate_pitch_slice(pitches: &[u8]) -> Result<(), ChordVoiceError> {
    if pitches.is_empty() {
        return Err(ChordVoiceError::EmptyChordNotes);
    }
    for &p in pitches {
        if p > MAX_MIDI_PITCH {
            return Err(ChordVoiceError::InvalidPitch(p));
        }
    }
    Ok(())
}

pub fn detect_parallel_fifths_octaves(
    prev: &[u8],
    next: &[u8],
) -> Result<Vec<ParallelViolation>, ChordVoiceError> {
    validate_pitch_slice(prev)?;
    validate_pitch_slice(next)?;
    if prev.len() != next.len() {
        return Err(ChordVoiceError::VoiceCountMismatch {
            prev_len: prev.len(),
            next_len: next.len(),
        });
    }
    let mut violations = Vec::new();
    let len = prev.len();
    for i in 0..len {
        for j in (i + 1)..len {
            let p1 = prev[i];
            let p2 = prev[j];
            let n1 = next[i];
            let n2 = next[j];
            let d1 = i16::from(n1) - i16::from(p1);
            let d2 = i16::from(n2) - i16::from(p2);
            if d1 == 0 || d2 == 0 || d1.signum() != d2.signum() {
                continue;
            }
            let prev_iv = p1.abs_diff(p2) % 12;
            let next_iv = n1.abs_diff(n2) % 12;
            if prev_iv == 7 && next_iv == 7 {
                violations.push(ParallelViolation {
                    kind: ParallelViolationKind::ParallelFifth,
                    lower_voice: i,
                    upper_voice: j,
                    prev_pair: (p1, p2),
                    next_pair: (n1, n2),
                });
            } else if prev_iv == 0 && next_iv == 0 {
                violations.push(ParallelViolation {
                    kind: ParallelViolationKind::ParallelOctave,
                    lower_voice: i,
                    upper_voice: j,
                    prev_pair: (p1, p2),
                    next_pair: (n1, n2),
                });
            }
        }
    }
    Ok(violations)
}

fn count_voice_crossings(pitches: &[u8]) -> usize {
    let mut count = 0usize;
    for i in 0..pitches.len() {
        for j in (i + 1)..pitches.len() {
            if pitches[i] > pitches[j] {
                count += 1;
            }
        }
    }
    count
}

fn compute_digest(
    prev: &[u8],
    next: &[u8],
    target_inversion: Inversion,
    violations: &[ParallelViolation],
    total_distance: u32,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for &b in prev {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= 0xFF;
    hash = hash.wrapping_mul(FNV_PRIME);
    for &b in next {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash ^= u64::from(target_inversion.index());
    hash = hash.wrapping_mul(FNV_PRIME);
    hash ^= u64::from(total_distance);
    hash = hash.wrapping_mul(FNV_PRIME);
    for v in violations {
        let tag = match v.kind {
            ParallelViolationKind::ParallelFifth => 5u64,
            ParallelViolationKind::ParallelOctave => 8u64,
        };
        hash ^= tag;
        hash = hash.wrapping_mul(FNV_PRIME);
        hash ^= v.lower_voice as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        hash ^= v.upper_voice as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn evaluate_voice_leading(
    prev: &[u8],
    next: &[u8],
    target_inversion: Inversion,
    policy: &VoiceLeadingPolicy,
) -> Result<VoiceLeadingEvaluation, ChordVoiceError> {
    policy.validate()?;
    validate_pitch_slice(prev)?;
    validate_pitch_slice(next)?;
    if prev.len() != next.len() {
        return Err(ChordVoiceError::VoiceCountMismatch {
            prev_len: prev.len(),
            next_len: next.len(),
        });
    }
    let mut moves = Vec::with_capacity(prev.len());
    let mut total_distance = 0u32;
    let mut max_leap = 0u8;
    let mut common_tones = 0usize;
    let mut leap_excess = 0u32;
    for idx in 0..prev.len() {
        let from_pitch = prev[idx];
        let to_pitch = next[idx];
        let delta = i16::from(to_pitch) - i16::from(from_pitch);
        let dist = from_pitch.abs_diff(to_pitch);
        if dist == 0 {
            common_tones += 1;
        }
        if dist > max_leap {
            max_leap = dist;
        }
        if dist > policy.leap_penalty_threshold {
            leap_excess += u32::from(dist - policy.leap_penalty_threshold);
        }
        total_distance += u32::from(dist);
        moves.push(VoiceLeadingMove {
            voice_index: idx,
            from_pitch,
            to_pitch,
            semitone_delta: delta,
        });
    }
    let crossing_count = count_voice_crossings(next);
    let parallel_violations = detect_parallel_fifths_octaves(prev, next)?;
    let mut parallel_cost = 0.0;
    for v in &parallel_violations {
        match v.kind {
            ParallelViolationKind::ParallelFifth => {
                parallel_cost += policy.parallel_fifth_penalty;
            }
            ParallelViolationKind::ParallelOctave => {
                parallel_cost += policy.parallel_octave_penalty;
            }
        }
    }
    let raw_cost = f64::from(total_distance) * policy.step_cost_weight
        + f64::from(leap_excess) * policy.leap_penalty_weight
        + parallel_cost
        + (crossing_count as f64) * policy.crossing_penalty
        - (common_tones as f64) * policy.common_tone_bonus;
    let total_cost = raw_cost.max(0.0);
    let score = (100.0 / (1.0 + total_cost * 0.05)).clamp(0.0, 100.0);
    let digest = compute_digest(
        prev,
        next,
        target_inversion,
        &parallel_violations,
        total_distance,
    );
    Ok(VoiceLeadingEvaluation {
        prev_voicing: prev.to_vec(),
        next_voicing: next.to_vec(),
        target_inversion,
        moves,
        total_distance,
        max_leap,
        common_tones,
        crossing_count,
        parallel_violations,
        total_cost,
        score,
        digest,
    })
}

fn collect_candidates_for_voice(pc: u8, range: PitchRange) -> Vec<u8> {
    let mut out = Vec::new();
    let mut pitch = pc;
    while pitch <= MAX_MIDI_PITCH {
        if range.contains(pitch) {
            out.push(pitch);
        }
        match pitch.checked_add(12) {
            Some(next) => pitch = next,
            None => break,
        }
    }
    if out.is_empty() {
        out.push(range.clamp_pitch(range.fold_pitch(pc)));
    }
    out
}

fn choose_best_candidate(prev_pitch: u8, candidates: &[u8], min_allowed: Option<u8>) -> Option<u8> {
    let mut best: Option<(u8, u8)> = None;
    for &cand in candidates {
        if let Some(lo) = min_allowed
            && cand < lo
        {
            continue;
        }
        let dist = prev_pitch.abs_diff(cand);
        match best {
            None => best = Some((dist, cand)),
            Some((best_dist, best_cand)) => {
                if dist < best_dist || (dist == best_dist && cand < best_cand) {
                    best = Some((dist, cand));
                }
            }
        }
    }
    best.map(|(_, cand)| cand)
}

fn build_nearest_voicing_for_inversion(
    prev: &[u8],
    chord: &ChordSpec,
    inversion: Inversion,
    policy: &VoiceLeadingPolicy,
) -> Option<Vec<u8>> {
    let intervals = chord.quality.intervals();
    let voice_count = intervals.len();
    if prev.len() != voice_count {
        return None;
    }
    let inv = inversion.index() as usize;
    let mut ordered_pcs = Vec::with_capacity(voice_count);
    for offset in 0..voice_count {
        let idx = (inv + offset) % voice_count;
        ordered_pcs.push((chord.root_pc + intervals[idx]) % 12);
    }
    let mut result = Vec::with_capacity(voice_count);
    for (voice_idx, &pc) in ordered_pcs.iter().enumerate() {
        let candidates = collect_candidates_for_voice(pc, policy.range);
        let min_allowed = if policy.allow_voice_crossing || voice_idx == 0 {
            None
        } else {
            result.last().copied()
        };
        match choose_best_candidate(prev[voice_idx], &candidates, min_allowed) {
            Some(chosen) => result.push(chosen),
            None => {
                let fallback = candidates.last().copied()?;
                result.push(fallback);
            }
        }
    }
    Some(result)
}

fn collect_all_ordered_voicings(
    prev: &[u8],
    chord: &ChordSpec,
    inversion: Inversion,
    policy: &VoiceLeadingPolicy,
    limit: usize,
) -> Vec<Vec<u8>> {
    let intervals = chord.quality.intervals();
    let voice_count = intervals.len();
    let inv = inversion.index() as usize;
    let mut pools = Vec::with_capacity(voice_count);
    for offset in 0..voice_count {
        let idx = (inv + offset) % voice_count;
        let pc = (chord.root_pc + intervals[idx]) % 12;
        pools.push(collect_candidates_for_voice(pc, policy.range));
    }
    let mut results = Vec::new();
    let mut current = Vec::with_capacity(voice_count);
    let mut seen = BTreeSet::new();
    expand_voicings(
        0,
        &pools,
        policy.allow_voice_crossing,
        &mut current,
        &mut results,
        &mut seen,
        limit,
    );
    if results.is_empty()
        && let Some(nearest) = build_nearest_voicing_for_inversion(prev, chord, inversion, policy)
    {
        results.push(nearest);
    }
    results
}

fn expand_voicings(
    depth: usize,
    pools: &[Vec<u8>],
    allow_crossing: bool,
    current: &mut Vec<u8>,
    results: &mut Vec<Vec<u8>>,
    seen: &mut BTreeSet<Vec<u8>>,
    limit: usize,
) {
    if results.len() >= limit {
        return;
    }
    if depth == pools.len() {
        if seen.insert(current.clone()) {
            results.push(current.clone());
        }
        return;
    }
    let prev_pitch = if depth == 0 {
        None
    } else {
        Some(current[depth - 1])
    };
    for &pitch in &pools[depth] {
        if !allow_crossing
            && let Some(lo) = prev_pitch
            && pitch < lo
        {
            continue;
        }
        current.push(pitch);
        expand_voicings(
            depth + 1,
            pools,
            allow_crossing,
            current,
            results,
            seen,
            limit,
        );
        current.pop();
        if results.len() >= limit {
            return;
        }
    }
}

pub fn solve_smooth_voice_leading(
    prev: &[u8],
    next_chord: &ChordSpec,
    policy: &VoiceLeadingPolicy,
) -> Result<VoiceLeadingEvaluation, ChordVoiceError> {
    policy.validate()?;
    validate_pitch_slice(prev)?;
    let required_voices = next_chord.quality.voice_count();
    if prev.len() != required_voices {
        return Err(ChordVoiceError::VoiceCountMismatch {
            prev_len: prev.len(),
            next_len: required_voices,
        });
    }
    let span = usize::from(policy.range.max_pitch - policy.range.min_pitch) + 1;
    if span < required_voices {
        return Err(ChordVoiceError::VoiceRangeTooNarrow {
            min: policy.range.min_pitch,
            max: policy.range.max_pitch,
            required: required_voices,
        });
    }
    let max_inv = next_chord.quality.max_inversion();
    let mut best: Option<VoiceLeadingEvaluation> = None;
    for idx in 0..=max_inv {
        let inv = Inversion::from_index(idx)?;
        let candidates = collect_all_ordered_voicings(prev, next_chord, inv, policy, 64);
        for candidate in candidates {
            let eval = evaluate_voice_leading(prev, &candidate, inv, policy)?;
            match &best {
                None => best = Some(eval),
                Some(current_best) => {
                    let better_cost = eval.total_cost + 1e-9 < current_best.total_cost;
                    let tied_cost = (eval.total_cost - current_best.total_cost).abs() <= 1e-9;
                    let better_inv =
                        eval.target_inversion.index() < current_best.target_inversion.index();
                    let tied_inv = eval.target_inversion == current_best.target_inversion;
                    let better_pitches = eval.next_voicing < current_best.next_voicing;
                    if better_cost || (tied_cost && (better_inv || (tied_inv && better_pitches))) {
                        best = Some(eval);
                    }
                }
            }
        }
    }
    match best {
        Some(eval) => Ok(eval),
        None => Err(ChordVoiceError::EmptyChordNotes),
    }
}

pub fn solve_progression(
    chords: &[ChordSpec],
    initial_inversion: Inversion,
    policy: &VoiceLeadingPolicy,
) -> Result<Vec<VoiceLeadingEvaluation>, ChordVoiceError> {
    policy.validate()?;
    if chords.is_empty() {
        return Err(ChordVoiceError::EmptyProgression);
    }
    initial_inversion.validate_for(chords[0].quality)?;
    let center = (i16::from(policy.range.min_pitch) + i16::from(policy.range.max_pitch)) / 2;
    let start_octave = ((center / 12) - 1).clamp(0, 9) as u8;
    let first_raw = chords[0].build_inversion_voicing(initial_inversion, start_octave)?;
    let mut current_voicing = Vec::with_capacity(first_raw.pitches.len());
    for &pitch in &first_raw.pitches {
        current_voicing.push(policy.range.fold_pitch(pitch));
    }
    if !policy.allow_voice_crossing {
        current_voicing.sort_unstable();
    }
    let mut results = Vec::with_capacity(chords.len().saturating_sub(1));
    for chord in &chords[1..] {
        let eval = solve_smooth_voice_leading(&current_voicing, chord, policy)?;
        current_voicing = eval.next_voicing.clone();
        results.push(eval);
    }
    Ok(results)
}

#[cfg(test)]
mod tests;
