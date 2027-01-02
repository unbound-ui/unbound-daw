use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MIDI_NOTE: u8 = 127;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const OCTAVE_SEMITONES: i16 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PitchClass(u8);

impl PitchClass {
    pub fn from_semitone(semitone: i16) -> Self {
        Self(semitone.rem_euclid(OCTAVE_SEMITONES) as u8)
    }

    pub fn as_u8(self) -> u8 {
        self.0
    }

    pub fn transpose(self, semitones: i16) -> Self {
        Self::from_semitone(i16::from(self.0) + semitones)
    }

    pub fn symbol(self) -> &'static str {
        match self.0 {
            0 => "C",
            1 => "Db",
            2 => "D",
            3 => "Eb",
            4 => "E",
            5 => "F",
            6 => "Gb",
            7 => "G",
            8 => "Ab",
            9 => "A",
            10 => "Bb",
            _ => "B",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordQuality {
    MajorTriad,
    MinorTriad,
    DiminishedTriad,
    AugmentedTriad,
    Sus2,
    Sus4,
    Major7,
    Dominant7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    MinorMajor7,
    Dominant7Sus4,
    Major9,
    Dominant9,
    Minor9,
    Dominant7Flat9,
    Dominant7Sharp9,
    Minor11,
    Dominant11,
    Major13,
    Dominant13,
    Minor13,
    Altered7,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChordToneRole {
    BassOverride,
    Root,
    Third,
    Fifth,
    Seventh,
    Ninth,
    Eleventh,
    Thirteenth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TensionAlteration {
    Flat5,
    Sharp5,
    Flat9,
    Sharp9,
    Sharp11,
    Flat13,
    Omit5,
    OmitRoot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSymbol {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass_override: Option<PitchClass>,
    pub alterations: BTreeSet<TensionAlteration>,
}

impl ChordSymbol {
    pub fn new(root: PitchClass, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            bass_override: None,
            alterations: BTreeSet::new(),
        }
    }

    pub fn with_bass(mut self, bass: PitchClass) -> Self {
        self.bass_override = Some(bass);
        self
    }

    pub fn with_alteration(mut self, alteration: TensionAlteration) -> Self {
        self.alterations.insert(alteration);
        self
    }

    pub fn tone_roles(&self) -> BTreeMap<ChordToneRole, u8> {
        let mut roles = base_quality_roles(self.quality);

        if self.alterations.contains(&TensionAlteration::Flat5) {
            roles.insert(ChordToneRole::Fifth, 6);
        }
        if self.alterations.contains(&TensionAlteration::Sharp5) {
            roles.insert(ChordToneRole::Fifth, 8);
        }
        if self.alterations.contains(&TensionAlteration::Flat9) {
            roles.insert(ChordToneRole::Ninth, 13);
        }
        if self.alterations.contains(&TensionAlteration::Sharp9) {
            roles.insert(ChordToneRole::Ninth, 15);
        }
        if self.alterations.contains(&TensionAlteration::Sharp11) {
            roles.insert(ChordToneRole::Eleventh, 18);
        }
        if self.alterations.contains(&TensionAlteration::Flat13) {
            roles.insert(ChordToneRole::Thirteenth, 20);
        }
        if self.alterations.contains(&TensionAlteration::Omit5) {
            roles.remove(&ChordToneRole::Fifth);
        }
        if self.alterations.contains(&TensionAlteration::OmitRoot) {
            roles.remove(&ChordToneRole::Root);
        }
        if let Some(bass) = self.bass_override {
            let offset = (i16::from(bass.as_u8()) - i16::from(self.root.as_u8()))
                .rem_euclid(OCTAVE_SEMITONES) as u8;
            roles.insert(ChordToneRole::BassOverride, offset);
        }

        roles
    }

    pub fn semitone_offsets(&self) -> Vec<u8> {
        let roles = self.tone_roles();
        let mut offsets = Vec::new();
        let mut seen = BTreeSet::new();
        for offset in roles.values() {
            if seen.insert(*offset) {
                offsets.push(*offset);
            }
        }
        offsets.sort_unstable();
        offsets
    }

    pub fn pitch_classes(&self) -> BTreeSet<PitchClass> {
        self.semitone_offsets()
            .into_iter()
            .map(|offset| self.root.transpose(i16::from(offset)))
            .collect()
    }
}

fn base_quality_roles(quality: ChordQuality) -> BTreeMap<ChordToneRole, u8> {
    let mut roles = BTreeMap::new();
    roles.insert(ChordToneRole::Root, 0);
    match quality {
        ChordQuality::MajorTriad => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 7);
        }
        ChordQuality::MinorTriad => {
            roles.insert(ChordToneRole::Third, 3);
            roles.insert(ChordToneRole::Fifth, 7);
        }
        ChordQuality::DiminishedTriad => {
            roles.insert(ChordToneRole::Third, 3);
            roles.insert(ChordToneRole::Fifth, 6);
        }
        ChordQuality::AugmentedTriad => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 8);
        }
        ChordQuality::Sus2 => {
            roles.insert(ChordToneRole::Third, 2);
            roles.insert(ChordToneRole::Fifth, 7);
        }
        ChordQuality::Sus4 => {
            roles.insert(ChordToneRole::Third, 5);
            roles.insert(ChordToneRole::Fifth, 7);
        }
        ChordQuality::Major7 => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 11);
        }
        ChordQuality::Dominant7 => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
        }
        ChordQuality::Minor7 => {
            roles.insert(ChordToneRole::Third, 3);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
        }
        ChordQuality::HalfDiminished7 => {
            roles.insert(ChordToneRole::Third, 3);
            roles.insert(ChordToneRole::Fifth, 6);
            roles.insert(ChordToneRole::Seventh, 10);
        }
        ChordQuality::Diminished7 => {
            roles.insert(ChordToneRole::Third, 3);
            roles.insert(ChordToneRole::Fifth, 6);
            roles.insert(ChordToneRole::Seventh, 9);
        }
        ChordQuality::MinorMajor7 => {
            roles.insert(ChordToneRole::Third, 3);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 11);
        }
        ChordQuality::Dominant7Sus4 => {
            roles.insert(ChordToneRole::Third, 5);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
        }
        ChordQuality::Major9 => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 11);
            roles.insert(ChordToneRole::Ninth, 14);
        }
        ChordQuality::Dominant9 => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
            roles.insert(ChordToneRole::Ninth, 14);
        }
        ChordQuality::Minor9 => {
            roles.insert(ChordToneRole::Third, 3);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
            roles.insert(ChordToneRole::Ninth, 14);
        }
        ChordQuality::Dominant7Flat9 => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
            roles.insert(ChordToneRole::Ninth, 13);
        }
        ChordQuality::Dominant7Sharp9 => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
            roles.insert(ChordToneRole::Ninth, 15);
        }
        ChordQuality::Minor11 => {
            roles.insert(ChordToneRole::Third, 3);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
            roles.insert(ChordToneRole::Ninth, 14);
            roles.insert(ChordToneRole::Eleventh, 17);
        }
        ChordQuality::Dominant11 => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
            roles.insert(ChordToneRole::Ninth, 14);
            roles.insert(ChordToneRole::Eleventh, 17);
        }
        ChordQuality::Major13 => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 11);
            roles.insert(ChordToneRole::Ninth, 14);
            roles.insert(ChordToneRole::Thirteenth, 21);
        }
        ChordQuality::Dominant13 => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
            roles.insert(ChordToneRole::Ninth, 14);
            roles.insert(ChordToneRole::Thirteenth, 21);
        }
        ChordQuality::Minor13 => {
            roles.insert(ChordToneRole::Third, 3);
            roles.insert(ChordToneRole::Fifth, 7);
            roles.insert(ChordToneRole::Seventh, 10);
            roles.insert(ChordToneRole::Ninth, 14);
            roles.insert(ChordToneRole::Thirteenth, 21);
        }
        ChordQuality::Altered7 => {
            roles.insert(ChordToneRole::Third, 4);
            roles.insert(ChordToneRole::Seventh, 10);
            roles.insert(ChordToneRole::Ninth, 15);
            roles.insert(ChordToneRole::Thirteenth, 20);
        }
    }
    roles
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoicingStyle {
    Close,
    Drop2,
    Drop3,
    Drop2And4,
    RootlessTypeA,
    RootlessTypeB,
    OpenSpread,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PitchRange {
    pub min_midi: u8,
    pub max_midi: u8,
}

impl PitchRange {
    pub fn new(min_midi: u8, max_midi: u8) -> Result<Self, VoicingError> {
        if min_midi > MAX_MIDI_NOTE || max_midi > MAX_MIDI_NOTE {
            return Err(VoicingError::InvalidPitchRange {
                min_midi,
                max_midi,
                detail: "音高边界超过合法 MIDI 范围 0 至 127",
            });
        }
        if min_midi > max_midi {
            return Err(VoicingError::InvalidPitchRange {
                min_midi,
                max_midi,
                detail: "音域下限不能高于音域上限",
            });
        }
        Ok(Self { min_midi, max_midi })
    }

    pub fn contains_all(&self, notes: &[u8]) -> bool {
        notes
            .iter()
            .all(|note| *note >= self.min_midi && *note <= self.max_midi)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowIntervalLimitPolicy {
    pub min_lower_note_by_interval: BTreeMap<u8, u8>,
}

impl LowIntervalLimitPolicy {
    pub fn standard_jazz() -> Self {
        let mut limits = BTreeMap::new();
        limits.insert(1, 52);
        limits.insert(2, 50);
        limits.insert(3, 48);
        limits.insert(4, 46);
        limits.insert(5, 46);
        limits.insert(6, 47);
        limits.insert(7, 34);
        limits.insert(8, 43);
        limits.insert(9, 41);
        limits.insert(10, 41);
        limits.insert(11, 41);
        Self {
            min_lower_note_by_interval: limits,
        }
    }

    pub fn check_voicing(&self, notes: &[u8]) -> Vec<LowIntervalViolation> {
        let mut sorted = notes.to_vec();
        sorted.sort_unstable();
        let mut violations = Vec::new();
        for pair in sorted.windows(2) {
            let lower = pair[0];
            let upper = pair[1];
            let interval = upper.saturating_sub(lower);
            if let Some(&min_allowed) = self.min_lower_note_by_interval.get(&interval)
                && lower < min_allowed
            {
                violations.push(LowIntervalViolation {
                    lower_note: lower,
                    upper_note: upper,
                    interval_semitones: interval,
                    min_allowed_lower_note: min_allowed,
                });
            }
        }
        violations
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LowIntervalViolation {
    pub lower_note: u8,
    pub upper_note: u8,
    pub interval_semitones: u8,
    pub min_allowed_lower_note: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoicingError {
    EmptyChordProgression,
    EmptyVoicing,
    InvalidPitchRange {
        min_midi: u8,
        max_midi: u8,
        detail: &'static str,
    },
    MidiOutOfBounds {
        raw_pitch: i16,
    },
    InsufficientNotesForStyle {
        style: VoicingStyle,
        required: usize,
        actual: usize,
    },
    InvalidInversion {
        inversion: usize,
        note_count: usize,
    },
    NoValidVoicingInRange {
        chord_index: usize,
        min_midi: u8,
        max_midi: u8,
        blocked_by_low_interval_limit: bool,
    },
    InvalidStrumParameter {
        detail: &'static str,
    },
}

impl fmt::Display for VoicingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyChordProgression => write!(f, "和弦进行不能为空"),
            Self::EmptyVoicing => write!(f, "和弦声部音符列表不能为空"),
            Self::InvalidPitchRange {
                min_midi,
                max_midi,
                detail,
            } => write!(f, "非法音域范围 [{}, {}]：{}", min_midi, max_midi, detail),
            Self::MidiOutOfBounds { raw_pitch } => {
                write!(
                    f,
                    "计算得到的音高 {} 超出合法 MIDI 范围 0 至 127",
                    raw_pitch
                )
            }
            Self::InsufficientNotesForStyle {
                style,
                required,
                actual,
            } => write!(
                f,
                "声部排列样式 {:?} 至少需要 {} 个音符，当前仅有 {} 个",
                style, required, actual
            ),
            Self::InvalidInversion {
                inversion,
                note_count,
            } => write!(
                f,
                "非法转位序号 {}，当前和弦仅有 {} 个音符",
                inversion, note_count
            ),
            Self::NoValidVoicingInRange {
                chord_index,
                min_midi,
                max_midi,
                blocked_by_low_interval_limit,
            } => {
                if *blocked_by_low_interval_limit {
                    write!(
                        f,
                        "第 {} 个和弦在音域 [{}, {}] 内全部候选排列均触发低音避浑浊间隔限制",
                        chord_index, min_midi, max_midi
                    )
                } else {
                    write!(
                        f,
                        "第 {} 个和弦在音域 [{}, {}] 内不存在合法的声部排列候选",
                        chord_index, min_midi, max_midi
                    )
                }
            }
            Self::InvalidStrumParameter { detail } => {
                write!(f, "扫弦微时参数无效：{}", detail)
            }
        }
    }
}

impl Error for VoicingError {}

fn to_midi_u8(raw: i16) -> Result<u8, VoicingError> {
    if !(0..=i16::from(MAX_MIDI_NOTE)).contains(&raw) {
        return Err(VoicingError::MidiOutOfBounds { raw_pitch: raw });
    }
    Ok(raw as u8)
}

fn role_or_default(roles: &BTreeMap<ChordToneRole, u8>, role: ChordToneRole, fallback: u8) -> u8 {
    match roles.get(&role) {
        Some(&val) => val,
        None => fallback,
    }
}

pub fn build_close_voicing(
    chord: &ChordSymbol,
    base_octave: i8,
    inversion: usize,
) -> Result<Vec<u8>, VoicingError> {
    let offsets = chord.semitone_offsets();
    if offsets.is_empty() {
        return Err(VoicingError::EmptyVoicing);
    }
    if inversion >= offsets.len() {
        return Err(VoicingError::InvalidInversion {
            inversion,
            note_count: offsets.len(),
        });
    }

    let root_midi = (i16::from(base_octave) + 1) * OCTAVE_SEMITONES + i16::from(chord.root.as_u8());
    let mut notes = Vec::with_capacity(offsets.len());
    for offset in offsets {
        notes.push(root_midi + i16::from(offset));
    }
    notes.sort_unstable();

    for _ in 0..inversion {
        let lowest = notes.remove(0);
        let top = match notes.last() {
            Some(&val) => val,
            None => lowest,
        };
        let mut raised = lowest + OCTAVE_SEMITONES;
        while raised <= top {
            raised += OCTAVE_SEMITONES;
        }
        notes.push(raised);
    }

    let mut result = Vec::with_capacity(notes.len());
    for pitch in notes {
        result.push(to_midi_u8(pitch)?);
    }
    result.sort_unstable();
    Ok(result)
}

pub fn apply_voicing_transform(
    close_notes: &[u8],
    style: VoicingStyle,
) -> Result<Vec<u8>, VoicingError> {
    if close_notes.is_empty() {
        return Err(VoicingError::EmptyVoicing);
    }
    let mut notes: Vec<i16> = close_notes.iter().map(|&n| i16::from(n)).collect();
    notes.sort_unstable();
    let len = notes.len();

    match style {
        VoicingStyle::Close | VoicingStyle::RootlessTypeA | VoicingStyle::RootlessTypeB => {}
        VoicingStyle::Drop2 => {
            if len < 4 {
                return Err(VoicingError::InsufficientNotesForStyle {
                    style,
                    required: 4,
                    actual: len,
                });
            }
            notes[len - 2] -= OCTAVE_SEMITONES;
        }
        VoicingStyle::Drop3 => {
            if len < 4 {
                return Err(VoicingError::InsufficientNotesForStyle {
                    style,
                    required: 4,
                    actual: len,
                });
            }
            notes[len - 3] -= OCTAVE_SEMITONES;
        }
        VoicingStyle::Drop2And4 => {
            if len < 4 {
                return Err(VoicingError::InsufficientNotesForStyle {
                    style,
                    required: 4,
                    actual: len,
                });
            }
            notes[len - 2] -= OCTAVE_SEMITONES;
            notes[len - 4] -= OCTAVE_SEMITONES;
        }
        VoicingStyle::OpenSpread => {
            if len < 3 {
                return Err(VoicingError::InsufficientNotesForStyle {
                    style,
                    required: 3,
                    actual: len,
                });
            }
            for (idx, pitch) in notes.iter_mut().enumerate() {
                if idx % 2 == 1 {
                    *pitch += OCTAVE_SEMITONES;
                }
            }
        }
    }

    notes.sort_unstable();
    let mut result = Vec::with_capacity(notes.len());
    for pitch in notes {
        result.push(to_midi_u8(pitch)?);
    }
    Ok(result)
}

pub fn build_rootless_voicing(
    chord: &ChordSymbol,
    base_octave: i8,
    is_type_b: bool,
) -> Result<Vec<u8>, VoicingError> {
    let roles = chord.tone_roles();
    let third = role_or_default(&roles, ChordToneRole::Third, 4);
    let fifth_or_13 = match chord.quality {
        ChordQuality::Dominant7
        | ChordQuality::Dominant9
        | ChordQuality::Dominant11
        | ChordQuality::Dominant13 => role_or_default(&roles, ChordToneRole::Thirteenth, 21),
        ChordQuality::Altered7 | ChordQuality::Dominant7Flat9 | ChordQuality::Dominant7Sharp9 => {
            role_or_default(&roles, ChordToneRole::Thirteenth, 20)
        }
        _ => role_or_default(&roles, ChordToneRole::Fifth, 7),
    };
    let seventh = role_or_default(&roles, ChordToneRole::Seventh, 11);
    let ninth = match chord.quality {
        ChordQuality::HalfDiminished7 => role_or_default(&roles, ChordToneRole::Eleventh, 17),
        ChordQuality::Dominant7Flat9 => 13,
        ChordQuality::Dominant7Sharp9 | ChordQuality::Altered7 => {
            role_or_default(&roles, ChordToneRole::Ninth, 15)
        }
        _ => role_or_default(&roles, ChordToneRole::Ninth, 14),
    };

    let ordered_pcs = if is_type_b {
        [seventh % 12, ninth % 12, third % 12, fifth_or_13 % 12]
    } else {
        [third % 12, fifth_or_13 % 12, seventh % 12, ninth % 12]
    };

    let root_midi = (i16::from(base_octave) + 1) * OCTAVE_SEMITONES + i16::from(chord.root.as_u8());
    let mut notes = Vec::with_capacity(4);
    let mut prev_pitch = root_midi + i16::from(ordered_pcs[0]);
    notes.push(to_midi_u8(prev_pitch)?);

    for &pc in &ordered_pcs[1..] {
        let mut candidate = root_midi + i16::from(pc);
        while candidate <= prev_pitch {
            candidate += OCTAVE_SEMITONES;
        }
        notes.push(to_midi_u8(candidate)?);
        prev_pitch = candidate;
    }

    Ok(notes)
}

pub fn build_voicing(
    chord: &ChordSymbol,
    style: VoicingStyle,
    base_octave: i8,
    inversion: usize,
) -> Result<Vec<u8>, VoicingError> {
    match style {
        VoicingStyle::RootlessTypeA => build_rootless_voicing(chord, base_octave, false),
        VoicingStyle::RootlessTypeB => build_rootless_voicing(chord, base_octave, true),
        other => {
            let close = build_close_voicing(chord, base_octave, inversion)?;
            apply_voicing_transform(&close, other)
        }
    }
}

pub fn l1_voice_leading_distance(prev: &[u8], next: &[u8]) -> u32 {
    if prev.is_empty() || next.is_empty() {
        return 0;
    }
    let mut a = prev.to_vec();
    let mut b = next.to_vec();
    a.sort_unstable();
    b.sort_unstable();

    if a.len() == b.len() {
        return a
            .iter()
            .zip(b.iter())
            .map(|(&x, &y)| u32::from(x.abs_diff(y)))
            .sum();
    }

    let (shorter, longer) = if a.len() <= b.len() { (a, b) } else { (b, a) };
    let mut total = 0u32;
    let mut used = vec![false; longer.len()];

    for &s_note in &shorter {
        let mut best_idx = 0usize;
        let mut best_dist = u8::MAX;
        for (idx, &l_note) in longer.iter().enumerate() {
            if !used[idx] {
                let d = s_note.abs_diff(l_note);
                if d < best_dist {
                    best_dist = d;
                    best_idx = idx;
                }
            }
        }
        used[best_idx] = true;
        total += u32::from(best_dist);
    }

    for (idx, &l_note) in longer.iter().enumerate() {
        if !used[idx] {
            let mut nearest = u8::MAX;
            for &s_note in &shorter {
                let d = s_note.abs_diff(l_note);
                if d < nearest {
                    nearest = d;
                }
            }
            total += u32::from(nearest);
        }
    }

    total
}

pub fn count_common_tones(prev: &[u8], next: &[u8]) -> usize {
    let prev_set: BTreeSet<u8> = prev.iter().copied().collect();
    let next_set: BTreeSet<u8> = next.iter().copied().collect();
    prev_set.intersection(&next_set).count()
}

fn count_parallel_perfects(prev: &[u8], next: &[u8]) -> u32 {
    if prev.len() != next.len() || prev.len() < 2 {
        return 0;
    }
    let mut count = 0u32;
    for i in 0..prev.len() {
        for j in (i + 1)..prev.len() {
            let prev_int = prev[j].abs_diff(prev[i]) % 12;
            let next_int = next[j].abs_diff(next[i]) % 12;
            if (prev_int == 0 || prev_int == 7) && prev_int == next_int {
                let move_i = i16::from(next[i]) - i16::from(prev[i]);
                let move_j = i16::from(next[j]) - i16::from(prev[j]);
                if move_i != 0 && move_j != 0 && move_i.signum() == move_j.signum() {
                    count += 1;
                }
            }
        }
    }
    count
}

#[derive(Debug, Clone)]
pub struct VoiceLeadingConfig {
    pub range: PitchRange,
    pub preferred_center_midi: u8,
    pub style: VoicingStyle,
    pub allow_rootless_ab_switch: bool,
    pub low_interval_policy: LowIntervalLimitPolicy,
    pub reject_low_interval_violations: bool,
    pub low_interval_penalty: u32,
    pub center_gravity_weight: u32,
    pub parallel_perfect_penalty: u32,
}

impl VoiceLeadingConfig {
    pub fn jazz_default(style: VoicingStyle) -> Result<Self, VoicingError> {
        Ok(Self {
            range: PitchRange::new(48, 79)?,
            preferred_center_midi: 62,
            style,
            allow_rootless_ab_switch: matches!(
                style,
                VoicingStyle::RootlessTypeA | VoicingStyle::RootlessTypeB
            ),
            low_interval_policy: LowIntervalLimitPolicy::standard_jazz(),
            reject_low_interval_violations: true,
            low_interval_penalty: 24,
            center_gravity_weight: 1,
            parallel_perfect_penalty: 4,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolvedChordVoicing {
    pub chord: ChordSymbol,
    pub style_used: VoicingStyle,
    pub inversion: usize,
    pub midi_notes: Vec<u8>,
    pub step_l1_distance: u32,
    pub common_tones: usize,
    pub low_interval_violations: Vec<LowIntervalViolation>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingSolution {
    pub steps: Vec<SolvedChordVoicing>,
    pub total_l1_distance: u32,
    pub total_cost: u32,
    pub total_common_tones: usize,
}

#[derive(Debug, Clone)]
struct CandidateVoicing {
    style_used: VoicingStyle,
    inversion: usize,
    midi_notes: Vec<u8>,
    violations: Vec<LowIntervalViolation>,
    static_cost: u32,
}

fn collect_candidates(
    chord: &ChordSymbol,
    config: &VoiceLeadingConfig,
    chord_index: usize,
) -> Result<Vec<CandidateVoicing>, VoicingError> {
    let styles_to_try: Vec<VoicingStyle> = if config.allow_rootless_ab_switch
        && matches!(
            config.style,
            VoicingStyle::RootlessTypeA | VoicingStyle::RootlessTypeB
        ) {
        vec![VoicingStyle::RootlessTypeA, VoicingStyle::RootlessTypeB]
    } else {
        vec![config.style]
    };

    let note_count = chord.semitone_offsets().len();
    if note_count == 0 {
        return Err(VoicingError::EmptyVoicing);
    }

    let mut seen_voicings: BTreeSet<Vec<u8>> = BTreeSet::new();
    let mut candidates = Vec::new();
    let mut had_in_range_before_lil = false;

    for style in styles_to_try {
        let max_inv = match style {
            VoicingStyle::RootlessTypeA | VoicingStyle::RootlessTypeB => 1,
            _ => note_count,
        };
        for inv in 0..max_inv {
            for octave in 0i8..=8i8 {
                let built = match build_voicing(chord, style, octave, inv) {
                    Ok(v) => v,
                    Err(VoicingError::MidiOutOfBounds { .. }) => continue,
                    Err(err) => return Err(err),
                };
                if !config.range.contains_all(&built) {
                    continue;
                }
                had_in_range_before_lil = true;
                let violations = config.low_interval_policy.check_voicing(&built);
                if config.reject_low_interval_violations && !violations.is_empty() {
                    continue;
                }
                if !seen_voicings.insert(built.clone()) {
                    continue;
                }

                let avg_pitch: u32 =
                    built.iter().map(|&n| u32::from(n)).sum::<u32>() / (built.len() as u32);
                let center_dist = avg_pitch.abs_diff(u32::from(config.preferred_center_midi));
                let lil_cost = (violations.len() as u32) * config.low_interval_penalty;
                let static_cost = center_dist * config.center_gravity_weight + lil_cost;

                candidates.push(CandidateVoicing {
                    style_used: style,
                    inversion: inv,
                    midi_notes: built,
                    violations,
                    static_cost,
                });
            }
        }
    }

    if candidates.is_empty() {
        return Err(VoicingError::NoValidVoicingInRange {
            chord_index,
            min_midi: config.range.min_midi,
            max_midi: config.range.max_midi,
            blocked_by_low_interval_limit: had_in_range_before_lil,
        });
    }

    Ok(candidates)
}

pub fn solve_progression_voice_leading(
    chords: &[ChordSymbol],
    config: &VoiceLeadingConfig,
) -> Result<VoiceLeadingSolution, VoicingError> {
    if chords.is_empty() {
        return Err(VoicingError::EmptyChordProgression);
    }
    let _ = PitchRange::new(config.range.min_midi, config.range.max_midi)?;

    let mut layers: Vec<Vec<CandidateVoicing>> = Vec::with_capacity(chords.len());
    for (idx, chord) in chords.iter().enumerate() {
        layers.push(collect_candidates(chord, config, idx)?);
    }

    let mut dp_costs: Vec<Vec<u32>> = Vec::with_capacity(layers.len());
    let mut dp_prev: Vec<Vec<Option<usize>>> = Vec::with_capacity(layers.len());

    let first_costs: Vec<u32> = layers[0].iter().map(|c| c.static_cost).collect();
    let first_prev = vec![None; layers[0].len()];
    dp_costs.push(first_costs);
    dp_prev.push(first_prev);

    for step in 1..layers.len() {
        let cur_len = layers[step].len();
        let prev_len = layers[step - 1].len();
        let mut cur_costs = vec![u32::MAX; cur_len];
        let mut cur_prev = vec![None; cur_len];

        for c_idx in 0..cur_len {
            let cur_cand = &layers[step][c_idx];
            for p_idx in 0..prev_len {
                let prev_cost = dp_costs[step - 1][p_idx];
                if prev_cost == u32::MAX {
                    continue;
                }
                let prev_cand = &layers[step - 1][p_idx];
                let l1 = l1_voice_leading_distance(&prev_cand.midi_notes, &cur_cand.midi_notes);
                let parallel_pen =
                    count_parallel_perfects(&prev_cand.midi_notes, &cur_cand.midi_notes)
                        * config.parallel_perfect_penalty;
                let transition = l1.saturating_mul(4).saturating_add(parallel_pen);
                let total = prev_cost
                    .saturating_add(transition)
                    .saturating_add(cur_cand.static_cost);
                if total < cur_costs[c_idx] {
                    cur_costs[c_idx] = total;
                    cur_prev[c_idx] = Some(p_idx);
                }
            }
        }

        dp_costs.push(cur_costs);
        dp_prev.push(cur_prev);
    }

    let last_layer = layers.len() - 1;
    let mut best_end_idx = 0usize;
    let mut best_total_cost = u32::MAX;
    for (idx, &cost) in dp_costs[last_layer].iter().enumerate() {
        if cost < best_total_cost {
            best_total_cost = cost;
            best_end_idx = idx;
        }
    }

    let mut chosen_indices = vec![0usize; layers.len()];
    let mut cursor = best_end_idx;
    for step in (0..layers.len()).rev() {
        chosen_indices[step] = cursor;
        if let Some(prev_idx) = dp_prev[step][cursor] {
            cursor = prev_idx;
        }
    }

    let mut steps = Vec::with_capacity(layers.len());
    let mut total_l1_distance = 0u32;
    let mut total_common_tones = 0usize;

    for step in 0..layers.len() {
        let cand = &layers[step][chosen_indices[step]];
        let (step_l1, common) = if step == 0 {
            (0u32, 0usize)
        } else {
            let prev_cand = &layers[step - 1][chosen_indices[step - 1]];
            (
                l1_voice_leading_distance(&prev_cand.midi_notes, &cand.midi_notes),
                count_common_tones(&prev_cand.midi_notes, &cand.midi_notes),
            )
        };
        total_l1_distance = total_l1_distance.saturating_add(step_l1);
        total_common_tones += common;

        steps.push(SolvedChordVoicing {
            chord: chords[step].clone(),
            style_used: cand.style_used,
            inversion: cand.inversion,
            midi_notes: cand.midi_notes.clone(),
            step_l1_distance: step_l1,
            common_tones: common,
            low_interval_violations: cand.violations.clone(),
        });
    }

    Ok(VoiceLeadingSolution {
        steps,
        total_l1_distance,
        total_cost: best_total_cost,
        total_common_tones,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumDirection {
    Down,
    Up,
    AlternateDownFirst,
    InsideOut,
    OutsideIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumCurve {
    Linear,
    EaseIn,
    EaseOut,
    HumanizedSCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityCurve {
    pub start_velocity: u8,
    pub end_velocity: u8,
    pub accent_bass_bonus: i8,
    pub accent_top_bonus: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrumSpec {
    pub direction: StrumDirection,
    pub total_spread_ticks: u32,
    pub timing_curve: StrumCurve,
    pub velocity_curve: VelocityCurve,
    pub gate_ticks: u32,
    pub trim_to_chord_end: bool,
    pub ppq: u16,
    pub bpm_x100: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StrummedNoteEvent {
    pub midi_note: u8,
    pub voice_index: usize,
    pub strum_order: usize,
    pub start_tick: u64,
    pub offset_ticks: u32,
    pub offset_ms: f64,
    pub duration_ticks: u32,
    pub velocity: u8,
}

fn evaluate_curve(curve: StrumCurve, t: f64) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    match curve {
        StrumCurve::Linear => clamped,
        StrumCurve::EaseIn => clamped * clamped,
        StrumCurve::EaseOut => 1.0 - (1.0 - clamped) * (1.0 - clamped),
        StrumCurve::HumanizedSCurve => clamped * clamped * (3.0 - 2.0 * clamped),
    }
}

fn build_strum_order(
    note_count: usize,
    direction: StrumDirection,
    chord_index: usize,
) -> Vec<usize> {
    match direction {
        StrumDirection::Down => (0..note_count).collect(),
        StrumDirection::Up => (0..note_count).rev().collect(),
        StrumDirection::AlternateDownFirst => {
            if chord_index % 2 == 0 {
                (0..note_count).collect()
            } else {
                (0..note_count).rev().collect()
            }
        }
        StrumDirection::InsideOut => {
            let mut order = Vec::with_capacity(note_count);
            let center = note_count / 2;
            order.push(center);
            let mut step = 1usize;
            while order.len() < note_count {
                if center >= step {
                    order.push(center - step);
                }
                if center + step < note_count && order.len() < note_count {
                    order.push(center + step);
                }
                step += 1;
            }
            order
        }
        StrumDirection::OutsideIn => {
            let mut order = Vec::with_capacity(note_count);
            let mut left = 0usize;
            let mut right = note_count - 1;
            while left <= right {
                order.push(left);
                if left < right {
                    order.push(right);
                }
                if right == 0 {
                    break;
                }
                left += 1;
                right -= 1;
            }
            order
        }
    }
}

pub fn expand_strum_events(
    voicing_notes: &[u8],
    chord_start_tick: u64,
    chord_index: usize,
    spec: &StrumSpec,
) -> Result<Vec<StrummedNoteEvent>, VoicingError> {
    if voicing_notes.is_empty() {
        return Err(VoicingError::EmptyVoicing);
    }
    if spec.ppq == 0 {
        return Err(VoicingError::InvalidStrumParameter {
            detail: "每四分音符刻度数 PPQ 必须大于 0",
        });
    }
    if spec.bpm_x100 == 0 {
        return Err(VoicingError::InvalidStrumParameter {
            detail: "曲速 BPM 必须大于 0",
        });
    }
    if spec.gate_ticks == 0 {
        return Err(VoicingError::InvalidStrumParameter {
            detail: "和弦时值 gate_ticks 必须大于 0",
        });
    }
    if spec.velocity_curve.start_velocity < MIN_MIDI_VELOCITY
        || spec.velocity_curve.start_velocity > MAX_MIDI_VELOCITY
        || spec.velocity_curve.end_velocity < MIN_MIDI_VELOCITY
        || spec.velocity_curve.end_velocity > MAX_MIDI_VELOCITY
    {
        return Err(VoicingError::InvalidStrumParameter {
            detail: "扫弦起止力度必须位于 1 至 127 之间",
        });
    }
    if spec.trim_to_chord_end && spec.total_spread_ticks >= spec.gate_ticks {
        return Err(VoicingError::InvalidStrumParameter {
            detail: "开启截齐至和弦结束时，扫弦总展宽必须小于和弦时值",
        });
    }

    let mut sorted = voicing_notes.to_vec();
    sorted.sort_unstable();
    let count = sorted.len();
    let order = build_strum_order(count, spec.direction, chord_index);
    let bpm = f64::from(spec.bpm_x100) / 100.0;
    let ms_per_tick = 60_000.0 / (bpm * f64::from(spec.ppq));

    let mut events = Vec::with_capacity(count);
    for (strum_idx, &voice_idx) in order.iter().enumerate() {
        let ratio = if count <= 1 {
            0.0
        } else {
            (strum_idx as f64) / ((count - 1) as f64)
        };
        let shaped = evaluate_curve(spec.timing_curve, ratio);
        let offset_ticks = (shaped * f64::from(spec.total_spread_ticks)).round() as u32;
        let offset_ms = f64::from(offset_ticks) * ms_per_tick;
        let duration_ticks = if spec.trim_to_chord_end {
            spec.gate_ticks.saturating_sub(offset_ticks).max(1)
        } else {
            spec.gate_ticks
        };

        let start_v = f64::from(spec.velocity_curve.start_velocity);
        let end_v = f64::from(spec.velocity_curve.end_velocity);
        let mut raw_vel = (start_v + (end_v - start_v) * ratio).round() as i16;
        if voice_idx == 0 {
            raw_vel += i16::from(spec.velocity_curve.accent_bass_bonus);
        }
        if voice_idx + 1 == count {
            raw_vel += i16::from(spec.velocity_curve.accent_top_bonus);
        }
        let velocity =
            raw_vel.clamp(i16::from(MIN_MIDI_VELOCITY), i16::from(MAX_MIDI_VELOCITY)) as u8;

        events.push(StrummedNoteEvent {
            midi_note: sorted[voice_idx],
            voice_index: voice_idx,
            strum_order: strum_idx,
            start_tick: chord_start_tick + u64::from(offset_ticks),
            offset_ticks,
            offset_ms,
            duration_ticks,
            velocity,
        });
    }

    Ok(events)
}

pub fn render_progression_strum_timeline(
    solution: &VoiceLeadingSolution,
    chord_duration_ticks: u64,
    spec: &StrumSpec,
) -> Result<BTreeMap<usize, Vec<StrummedNoteEvent>>, VoicingError> {
    if chord_duration_ticks == 0 {
        return Err(VoicingError::InvalidStrumParameter {
            detail: "每个和弦的步进时值必须大于 0",
        });
    }
    let mut timeline = BTreeMap::new();
    for (idx, step) in solution.steps.iter().enumerate() {
        let start_tick = (idx as u64).saturating_mul(chord_duration_ticks);
        let events = expand_strum_events(&step.midi_notes, start_tick, idx, spec)?;
        timeline.insert(idx, events);
    }
    Ok(timeline)
}

#[cfg(test)]
mod tests;
