use std::error::Error;
use std::fmt;

const MAX_MIDI_NOTE: u8 = 127;
const PITCH_CLASS_COUNT: u8 = 12;
const PITCH_CLASS_MASK_ALL: u16 = 0x0fff;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

const INTERVALS_MAJOR: [u8; 3] = [0, 4, 7];
const INTERVALS_MINOR: [u8; 3] = [0, 3, 7];
const INTERVALS_DIM: [u8; 3] = [0, 3, 6];
const INTERVALS_AUG: [u8; 3] = [0, 4, 8];
const INTERVALS_MAJ7: [u8; 4] = [0, 4, 7, 11];
const INTERVALS_DOM7: [u8; 4] = [0, 4, 7, 10];
const INTERVALS_MIN7: [u8; 4] = [0, 3, 7, 10];
const INTERVALS_HALF_DIM7: [u8; 4] = [0, 3, 6, 10];
const INTERVALS_DIM7: [u8; 4] = [0, 3, 6, 9];
const INTERVALS_SUS2: [u8; 3] = [0, 2, 7];
const INTERVALS_SUS4: [u8; 3] = [0, 5, 7];

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordVoicingError {
    EmptyIntervalSet,
    InvalidPitchClassMask { mask: u16 },
    InvalidPitchClass { pitch_class: u8 },
    MidiPitchOutOfRange { note: i16 },
    VoicingTooFewNotes { required: usize, actual: usize },
    EmptyVoicing,
    MismatchedVoiceCount { from_count: usize, to_count: usize },
    InvalidInversionOrder { order: usize, note_count: usize },
    SlashBassOutOfRange { note: i16 },
    DuplicateIntervalPitchClass { pitch_class: u8 },
    InvalidRange { low: u8, high: u8 },
}

impl fmt::Display for ChordVoicingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIntervalSet => write!(f, "和弦音程集合不能为空"),
            Self::InvalidPitchClassMask { mask } => {
                write!(f, "音级掩码无效: {mask:#06x}，仅允许低 12 位非零掩码")
            }
            Self::InvalidPitchClass { pitch_class } => {
                write!(f, "音级编号越界: {pitch_class}，有效范围为 0..=11")
            }
            Self::MidiPitchOutOfRange { note } => {
                write!(f, "MIDI 音高越界: {note}，有效范围为 0..=127")
            }
            Self::VoicingTooFewNotes { required, actual } => {
                write!(
                    f,
                    "当前排列变换至少需要 {required} 个音符，实际仅 {actual} 个"
                )
            }
            Self::EmptyVoicing => write!(f, "和弦排列音符列表不能为空"),
            Self::MismatchedVoiceCount {
                from_count,
                to_count,
            } => write!(
                f,
                "声部进行连接两端声部数量不一致: {from_count} 与 {to_count}"
            ),
            Self::InvalidInversionOrder { order, note_count } => {
                write!(
                    f,
                    "转位阶数越界: 请求阶数 {order}，当前和弦音数 {note_count}"
                )
            }
            Self::SlashBassOutOfRange { note } => {
                write!(f, "斜杠低音越界: {note}，有效范围为 0..=127")
            }
            Self::DuplicateIntervalPitchClass { pitch_class } => {
                write!(f, "自定义音程集合包含重复音级: {pitch_class}")
            }
            Self::InvalidRange { low, high } => {
                write!(f, "音域范围无效: 下界 {low} 高于上界 {high}")
            }
        }
    }
}

impl Error for ChordVoicingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    Major,
    Minor,
    Dim,
    Aug,
    Maj7,
    Dom7,
    Min7,
    HalfDim7,
    Dim7,
    Sus2,
    Sus4,
}

impl ChordQuality {
    pub fn all() -> [Self; 11] {
        [
            Self::Major,
            Self::Minor,
            Self::Dim,
            Self::Aug,
            Self::Maj7,
            Self::Dom7,
            Self::Min7,
            Self::HalfDim7,
            Self::Dim7,
            Self::Sus2,
            Self::Sus4,
        ]
    }

    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &INTERVALS_MAJOR,
            Self::Minor => &INTERVALS_MINOR,
            Self::Dim => &INTERVALS_DIM,
            Self::Aug => &INTERVALS_AUG,
            Self::Maj7 => &INTERVALS_MAJ7,
            Self::Dom7 => &INTERVALS_DOM7,
            Self::Min7 => &INTERVALS_MIN7,
            Self::HalfDim7 => &INTERVALS_HALF_DIM7,
            Self::Dim7 => &INTERVALS_DIM7,
            Self::Sus2 => &INTERVALS_SUS2,
            Self::Sus4 => &INTERVALS_SUS4,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Major => "Major",
            Self::Minor => "Minor",
            Self::Dim => "Dim",
            Self::Aug => "Aug",
            Self::Maj7 => "Maj7",
            Self::Dom7 => "Dom7",
            Self::Min7 => "Min7",
            Self::HalfDim7 => "HalfDim7",
            Self::Dim7 => "Dim7",
            Self::Sus2 => "Sus2",
            Self::Sus4 => "Sus4",
        }
    }

    pub fn pitch_class_mask(self) -> u16 {
        let mut mask = 0u16;
        for &interval in self.intervals() {
            mask |= 1u16 << (interval % PITCH_CLASS_COUNT);
        }
        mask
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DropVoicingKind {
    Close,
    Drop2,
    Drop3,
    Drop2And4,
    OpenSpread,
}

impl DropVoicingKind {
    pub fn min_note_count(self) -> usize {
        match self {
            Self::Close => 1,
            Self::Drop2 => 3,
            Self::Drop3 => 4,
            Self::Drop2And4 => 4,
            Self::OpenSpread => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Close => "Close",
            Self::Drop2 => "Drop2",
            Self::Drop3 => "Drop3",
            Self::Drop2And4 => "Drop2And4",
            Self::OpenSpread => "OpenSpread",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PitchClassMask {
    bits: u16,
}

impl PitchClassMask {
    pub fn from_raw(mask: u16) -> Result<Self, ChordVoicingError> {
        if mask == 0 || (mask & !PITCH_CLASS_MASK_ALL) != 0 {
            return Err(ChordVoicingError::InvalidPitchClassMask { mask });
        }
        Ok(Self { bits: mask })
    }

    pub fn from_intervals(root_pc: u8, intervals: &[u8]) -> Result<Self, ChordVoicingError> {
        validate_pitch_class(root_pc)?;
        if intervals.is_empty() {
            return Err(ChordVoicingError::EmptyIntervalSet);
        }
        let mut bits = 0u16;
        for &interval in intervals {
            let pc = (root_pc + (interval % PITCH_CLASS_COUNT)) % PITCH_CLASS_COUNT;
            bits |= 1u16 << pc;
        }
        Ok(Self { bits })
    }

    pub fn from_midi_notes(notes: &[u8]) -> Result<Self, ChordVoicingError> {
        if notes.is_empty() {
            return Err(ChordVoicingError::EmptyVoicing);
        }
        let mut bits = 0u16;
        for &note in notes {
            validate_midi_note(note as i16)?;
            let pc = note % PITCH_CLASS_COUNT;
            bits |= 1u16 << pc;
        }
        Ok(Self { bits })
    }

    pub fn bits(self) -> u16 {
        self.bits
    }

    pub fn contains(self, pitch_class: u8) -> bool {
        if pitch_class >= PITCH_CLASS_COUNT {
            return false;
        }
        (self.bits & (1u16 << pitch_class)) != 0
    }

    pub fn count(self) -> u32 {
        self.bits.count_ones()
    }

    pub fn to_pitch_classes(self) -> Vec<u8> {
        let mut result = Vec::new();
        for pc in 0..PITCH_CLASS_COUNT {
            if self.contains(pc) {
                result.push(pc);
            }
        }
        result
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChordSpec {
    root_pc: u8,
    quality: Option<ChordQuality>,
    intervals: Vec<u8>,
    mask: PitchClassMask,
    slash_bass: Option<u8>,
}

impl ChordSpec {
    pub fn from_quality(root_pc: u8, quality: ChordQuality) -> Result<Self, ChordVoicingError> {
        validate_pitch_class(root_pc)?;
        let intervals = quality.intervals().to_vec();
        let mask = PitchClassMask::from_intervals(root_pc, &intervals)?;
        Ok(Self {
            root_pc,
            quality: Some(quality),
            intervals,
            mask,
            slash_bass: None,
        })
    }

    pub fn from_custom_intervals(root_pc: u8, intervals: &[u8]) -> Result<Self, ChordVoicingError> {
        validate_pitch_class(root_pc)?;
        if intervals.is_empty() {
            return Err(ChordVoicingError::EmptyIntervalSet);
        }
        let mut seen = 0u16;
        let mut normalized = Vec::with_capacity(intervals.len());
        for &interval in intervals {
            let pc = interval % PITCH_CLASS_COUNT;
            let bit = 1u16 << pc;
            if (seen & bit) != 0 {
                return Err(ChordVoicingError::DuplicateIntervalPitchClass { pitch_class: pc });
            }
            seen |= bit;
            normalized.push(pc);
        }
        normalized.sort_unstable();
        let mask = PitchClassMask::from_intervals(root_pc, &normalized)?;
        Ok(Self {
            root_pc,
            quality: None,
            intervals: normalized,
            mask,
            slash_bass: None,
        })
    }

    pub fn from_pitch_class_mask(root_pc: u8, raw_mask: u16) -> Result<Self, ChordVoicingError> {
        validate_pitch_class(root_pc)?;
        let mask = PitchClassMask::from_raw(raw_mask)?;
        let mut intervals = Vec::new();
        for offset in 0..PITCH_CLASS_COUNT {
            let pc = (root_pc + offset) % PITCH_CLASS_COUNT;
            if mask.contains(pc) {
                intervals.push(offset);
            }
        }
        if intervals.is_empty() {
            return Err(ChordVoicingError::EmptyIntervalSet);
        }
        Ok(Self {
            root_pc,
            quality: None,
            intervals,
            mask,
            slash_bass: None,
        })
    }

    pub fn with_slash_bass(mut self, bass_note: u8) -> Result<Self, ChordVoicingError> {
        if bass_note > MAX_MIDI_NOTE {
            return Err(ChordVoicingError::SlashBassOutOfRange {
                note: bass_note as i16,
            });
        }
        self.slash_bass = Some(bass_note);
        Ok(self)
    }

    pub fn root_pc(&self) -> u8 {
        self.root_pc
    }

    pub fn quality(&self) -> Option<ChordQuality> {
        self.quality
    }

    pub fn intervals(&self) -> &[u8] {
        &self.intervals
    }

    pub fn pitch_class_mask(&self) -> PitchClassMask {
        self.mask
    }

    pub fn slash_bass(&self) -> Option<u8> {
        self.slash_bass
    }

    pub fn build_root_voicing(&self, base_midi: u8) -> Result<ChordVoicing, ChordVoicingError> {
        validate_midi_note(base_midi as i16)?;
        let base_pc = base_midi % PITCH_CLASS_COUNT;
        let shift = (self.root_pc + PITCH_CLASS_COUNT - base_pc) % PITCH_CLASS_COUNT;
        let anchor = base_midi as i16 + shift as i16;
        let mut notes = Vec::with_capacity(self.intervals.len());
        for &interval in &self.intervals {
            let note = anchor + interval as i16;
            validate_midi_note(note)?;
            notes.push(note as u8);
        }
        let mut voicing = ChordVoicing::new(notes, 0, DropVoicingKind::Close, None)?;
        if let Some(bass) = self.slash_bass {
            voicing = voicing.apply_slash_bass(bass)?;
        }
        Ok(voicing)
    }

    pub fn build_inversion_voicing(
        &self,
        base_midi: u8,
        inversion_order: usize,
        allow_wrap: bool,
    ) -> Result<ChordVoicing, ChordVoicingError> {
        let root_voicing = self.build_root_voicing(base_midi)?;
        if allow_wrap {
            root_voicing.apply_inversion(inversion_order)
        } else {
            root_voicing.apply_inversion_checked(inversion_order)
        }
    }

    pub fn fnv1a_checksum(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_byte(self.root_pc);
        hasher.write_u16(self.mask.bits());
        hasher.write_u64(self.intervals.len() as u64);
        for &interval in &self.intervals {
            hasher.write_byte(interval);
        }
        match self.slash_bass {
            Some(bass) => {
                hasher.write_byte(1);
                hasher.write_byte(bass);
            }
            None => hasher.write_byte(0),
        }
        hasher.finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChordVoicing {
    notes: Vec<u8>,
    inversion_order: usize,
    drop_kind: DropVoicingKind,
    slash_bass: Option<u8>,
}

impl ChordVoicing {
    pub fn new(
        mut notes: Vec<u8>,
        inversion_order: usize,
        drop_kind: DropVoicingKind,
        slash_bass: Option<u8>,
    ) -> Result<Self, ChordVoicingError> {
        if notes.is_empty() {
            return Err(ChordVoicingError::EmptyVoicing);
        }
        for &note in &notes {
            validate_midi_note(note as i16)?;
        }
        if let Some(bass) = slash_bass {
            if bass > MAX_MIDI_NOTE {
                return Err(ChordVoicingError::SlashBassOutOfRange { note: bass as i16 });
            }
        }
        notes.sort_unstable();
        Ok(Self {
            notes,
            inversion_order,
            drop_kind,
            slash_bass,
        })
    }

    pub fn notes(&self) -> &[u8] {
        &self.notes
    }

    pub fn inversion_order(&self) -> usize {
        self.inversion_order
    }

    pub fn drop_kind(&self) -> DropVoicingKind {
        self.drop_kind
    }

    pub fn slash_bass(&self) -> Option<u8> {
        self.slash_bass
    }

    pub fn pitch_class_mask(&self) -> Result<PitchClassMask, ChordVoicingError> {
        PitchClassMask::from_midi_notes(&self.notes)
    }

    pub fn span_semitones(&self) -> u8 {
        match (self.notes.first(), self.notes.last()) {
            (Some(&low), Some(&high)) => high.saturating_sub(low),
            _ => 0,
        }
    }

    pub fn apply_inversion(&self, steps: usize) -> Result<Self, ChordVoicingError> {
        if self.notes.is_empty() {
            return Err(ChordVoicingError::EmptyVoicing);
        }
        let mut notes = self.notes.clone();
        notes.sort_unstable();
        let len = notes.len();
        for _ in 0..steps {
            let lowest = notes.remove(0) as i16;
            let raised = lowest + PITCH_CLASS_COUNT as i16;
            validate_midi_note(raised)?;
            notes.push(raised as u8);
            notes.sort_unstable();
        }
        let next_order = (self.inversion_order + steps) % len;
        Self::new(notes, next_order, self.drop_kind, self.slash_bass)
    }

    pub fn apply_inversion_checked(&self, order: usize) -> Result<Self, ChordVoicingError> {
        let len = self.notes.len();
        if len == 0 {
            return Err(ChordVoicingError::EmptyVoicing);
        }
        if order >= len {
            return Err(ChordVoicingError::InvalidInversionOrder {
                order,
                note_count: len,
            });
        }
        self.apply_inversion(order)
    }

    pub fn apply_slash_bass(&self, bass_note: u8) -> Result<Self, ChordVoicingError> {
        if bass_note > MAX_MIDI_NOTE {
            return Err(ChordVoicingError::SlashBassOutOfRange {
                note: bass_note as i16,
            });
        }
        if self.notes.is_empty() {
            return Err(ChordVoicingError::EmptyVoicing);
        }
        let mut updated = Vec::with_capacity(self.notes.len() + 1);
        updated.push(bass_note);
        let bass_pc = bass_note % PITCH_CLASS_COUNT;
        for &note in &self.notes {
            if note == bass_note {
                continue;
            }
            if note % PITCH_CLASS_COUNT == bass_pc && note < bass_note {
                continue;
            }
            let mut candidate = note as i16;
            while candidate <= bass_note as i16 {
                candidate += PITCH_CLASS_COUNT as i16;
            }
            validate_midi_note(candidate)?;
            updated.push(candidate as u8);
        }
        updated.sort_unstable();
        Self::new(
            updated,
            self.inversion_order,
            self.drop_kind,
            Some(bass_note),
        )
    }

    pub fn apply_drop(&self, kind: DropVoicingKind) -> Result<Self, ChordVoicingError> {
        let len = self.notes.len();
        let required = kind.min_note_count();
        if len < required {
            return Err(ChordVoicingError::VoicingTooFewNotes {
                required,
                actual: len,
            });
        }
        let mut notes = self.notes.clone();
        notes.sort_unstable();

        match kind {
            DropVoicingKind::Close => {
                let mut closed = Vec::with_capacity(len);
                let first = notes[0];
                closed.push(first);
                let mut prev = first as i16;
                for &note in &notes[1..] {
                    let pc = note % PITCH_CLASS_COUNT;
                    let mut candidate = prev + 1;
                    let rem = (pc as i16 - (candidate % PITCH_CLASS_COUNT as i16)
                        + PITCH_CLASS_COUNT as i16)
                        % PITCH_CLASS_COUNT as i16;
                    candidate += rem;
                    validate_midi_note(candidate)?;
                    closed.push(candidate as u8);
                    prev = candidate;
                }
                notes = closed;
            }
            DropVoicingKind::Drop2 => {
                let idx = len - 2;
                let dropped = notes[idx] as i16 - PITCH_CLASS_COUNT as i16;
                validate_midi_note(dropped)?;
                notes[idx] = dropped as u8;
            }
            DropVoicingKind::Drop3 => {
                let idx = len - 3;
                let dropped = notes[idx] as i16 - PITCH_CLASS_COUNT as i16;
                validate_midi_note(dropped)?;
                notes[idx] = dropped as u8;
            }
            DropVoicingKind::Drop2And4 => {
                let idx2 = len - 2;
                let idx4 = len - 4;
                let dropped2 = notes[idx2] as i16 - PITCH_CLASS_COUNT as i16;
                let dropped4 = notes[idx4] as i16 - PITCH_CLASS_COUNT as i16;
                validate_midi_note(dropped2)?;
                validate_midi_note(dropped4)?;
                notes[idx2] = dropped2 as u8;
                notes[idx4] = dropped4 as u8;
            }
            DropVoicingKind::OpenSpread => {
                for (idx, note) in notes.iter_mut().enumerate() {
                    if idx % 2 == 1 {
                        let raised = *note as i16 + PITCH_CLASS_COUNT as i16;
                        validate_midi_note(raised)?;
                        *note = raised as u8;
                    }
                }
            }
        }

        Self::new(notes, self.inversion_order, kind, self.slash_bass)
    }

    pub fn fnv1a_checksum(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_u64(self.notes.len() as u64);
        for &note in &self.notes {
            hasher.write_byte(note);
        }
        hasher.write_u64(self.inversion_order as u64);
        hasher.write_byte(match self.drop_kind {
            DropVoicingKind::Close => 0,
            DropVoicingKind::Drop2 => 1,
            DropVoicingKind::Drop3 => 2,
            DropVoicingKind::Drop2And4 => 3,
            DropVoicingKind::OpenSpread => 4,
        });
        match self.slash_bass {
            Some(bass) => {
                hasher.write_byte(1);
                hasher.write_byte(bass);
            }
            None => hasher.write_byte(0),
        }
        hasher.finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct VoiceMovement {
    pub voice_index: usize,
    pub from_note: u8,
    pub to_note: u8,
    pub delta_semitones: i16,
    pub abs_distance: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct VoiceLeadingResult {
    pub movements: Vec<VoiceMovement>,
    pub total_distance: u32,
    pub max_leap: u8,
    pub parallel_fifths: usize,
    pub parallel_octaves: usize,
    pub checksum: u64,
}

impl VoiceLeadingResult {
    pub fn warning_count(&self) -> usize {
        self.parallel_fifths + self.parallel_octaves
    }
}

pub fn solve_voice_leading(
    from: &ChordVoicing,
    to: &ChordVoicing,
) -> Result<VoiceLeadingResult, ChordVoicingError> {
    let from_notes = from.notes();
    let to_notes = to.notes();
    if from_notes.is_empty() || to_notes.is_empty() {
        return Err(ChordVoicingError::EmptyVoicing);
    }
    if from_notes.len() != to_notes.len() {
        return Err(ChordVoicingError::MismatchedVoiceCount {
            from_count: from_notes.len(),
            to_count: to_notes.len(),
        });
    }

    let mut movements = Vec::with_capacity(from_notes.len());
    let mut total_distance = 0u32;
    let mut max_leap = 0u8;

    for (idx, (&src, &dst)) in from_notes.iter().zip(to_notes.iter()).enumerate() {
        let delta = dst as i16 - src as i16;
        let abs = delta.unsigned_abs() as u8;
        total_distance += abs as u32;
        if abs > max_leap {
            max_leap = abs;
        }
        movements.push(VoiceMovement {
            voice_index: idx,
            from_note: src,
            to_note: dst,
            delta_semitones: delta,
            abs_distance: abs,
        });
    }

    let mut parallel_fifths = 0usize;
    let mut parallel_octaves = 0usize;

    for i in 0..movements.len() {
        for j in (i + 1)..movements.len() {
            let m_i = movements[i];
            let m_j = movements[j];
            let same_direction = (m_i.delta_semitones > 0 && m_j.delta_semitones > 0)
                || (m_i.delta_semitones < 0 && m_j.delta_semitones < 0);
            if !same_direction {
                continue;
            }
            let prev_interval = (m_j.from_note as i16 - m_i.from_note as i16).unsigned_abs() % 12;
            let next_interval = (m_j.to_note as i16 - m_i.to_note as i16).unsigned_abs() % 12;
            if prev_interval == 7 && next_interval == 7 {
                parallel_fifths += 1;
            } else if prev_interval == 0 && next_interval == 0 {
                parallel_octaves += 1;
            }
        }
    }

    let mut hasher = Fnv1a64::new();
    hasher.write_u64(movements.len() as u64);
    for m in &movements {
        hasher.write_byte(m.from_note);
        hasher.write_byte(m.to_note);
    }
    hasher.write_u32(total_distance);
    hasher.write_byte(max_leap);
    hasher.write_u64(parallel_fifths as u64);
    hasher.write_u64(parallel_octaves as u64);

    Ok(VoiceLeadingResult {
        movements,
        total_distance,
        max_leap,
        parallel_fifths,
        parallel_octaves,
        checksum: hasher.finish(),
    })
}

pub fn solve_voice_leading_in_range(
    from: &ChordVoicing,
    target: &ChordSpec,
    low: u8,
    high: u8,
) -> Result<(ChordVoicing, VoiceLeadingResult), ChordVoicingError> {
    if low > high {
        return Err(ChordVoicingError::InvalidRange { low, high });
    }
    validate_midi_note(low as i16)?;
    validate_midi_note(high as i16)?;

    let from_notes = from.notes();
    let target_pcs = target.pitch_class_mask().to_pitch_classes();
    if from_notes.is_empty() {
        return Err(ChordVoicingError::EmptyVoicing);
    }
    if from_notes.len() != target_pcs.len() {
        return Err(ChordVoicingError::MismatchedVoiceCount {
            from_count: from_notes.len(),
            to_count: target_pcs.len(),
        });
    }

    let mut candidates = Vec::new();
    for &pc in &target_pcs {
        let mut opts = Vec::new();
        let mut note = low as i16 + ((pc as i16 - (low % PITCH_CLASS_COUNT) as i16 + 12) % 12);
        while note <= high as i16 {
            opts.push(note as u8);
            note += PITCH_CLASS_COUNT as i16;
        }
        if opts.is_empty() {
            return Err(ChordVoicingError::MidiPitchOutOfRange { note: low as i16 });
        }
        candidates.push(opts);
    }

    let mut best_voicing: Option<ChordVoicing> = None;
    let mut best_result: Option<VoiceLeadingResult> = None;
    let mut current = vec![0u8; target_pcs.len()];

    search_best_voicing(
        from,
        &candidates,
        0,
        &mut current,
        &mut best_voicing,
        &mut best_result,
    )?;

    match (best_voicing, best_result) {
        (Some(v), Some(r)) => Ok((v, r)),
        _ => Err(ChordVoicingError::EmptyVoicing),
    }
}

fn search_best_voicing(
    from: &ChordVoicing,
    candidates: &[Vec<u8>],
    depth: usize,
    current: &mut [u8],
    best_voicing: &mut Option<ChordVoicing>,
    best_result: &mut Option<VoiceLeadingResult>,
) -> Result<(), ChordVoicingError> {
    if depth == candidates.len() {
        let voicing = ChordVoicing::new(current.to_vec(), 0, DropVoicingKind::Close, None)?;
        let result = solve_voice_leading(from, &voicing)?;
        let is_better = match best_result {
            None => true,
            Some(prev) => {
                (
                    result.total_distance,
                    result.max_leap,
                    result.warning_count(),
                    result.checksum,
                ) < (
                    prev.total_distance,
                    prev.max_leap,
                    prev.warning_count(),
                    prev.checksum,
                )
            }
        };
        if is_better {
            *best_voicing = Some(voicing);
            *best_result = Some(result);
        }
        return Ok(());
    }

    for &note in &candidates[depth] {
        current[depth] = note;
        search_best_voicing(
            from,
            candidates,
            depth + 1,
            current,
            best_voicing,
            best_result,
        )?;
    }
    Ok(())
}

pub fn sort_voicings_deterministically(voicings: &mut [ChordVoicing]) {
    voicings.sort_by(|a, b| {
        (
            a.notes(),
            a.inversion_order(),
            a.drop_kind(),
            a.slash_bass(),
            a.fnv1a_checksum(),
        )
            .cmp(&(
                b.notes(),
                b.inversion_order(),
                b.drop_kind(),
                b.slash_bass(),
                b.fnv1a_checksum(),
            ))
    });
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hasher = Fnv1a64::new();
    for &byte in bytes {
        hasher.write_byte(byte);
    }
    hasher.finish()
}

pub fn checksum_voicing_sequence(voicings: &[ChordVoicing]) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_u64(voicings.len() as u64);
    for voicing in voicings {
        hasher.write_u64(voicing.fnv1a_checksum());
    }
    hasher.finish()
}

fn validate_pitch_class(pc: u8) -> Result<(), ChordVoicingError> {
    if pc >= PITCH_CLASS_COUNT {
        return Err(ChordVoicingError::InvalidPitchClass { pitch_class: pc });
    }
    Ok(())
}

fn validate_midi_note(note: i16) -> Result<(), ChordVoicingError> {
    if !(0..=MAX_MIDI_NOTE as i16).contains(&note) {
        return Err(ChordVoicingError::MidiPitchOutOfRange { note });
    }
    Ok(())
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV1A_OFFSET_BASIS,
        }
    }

    fn write_byte(&mut self, byte: u8) {
        self.state ^= byte as u64;
        self.state = self.state.wrapping_mul(FNV1A_PRIME);
    }

    fn write_u16(&mut self, value: u16) {
        for byte in value.to_le_bytes() {
            self.write_byte(byte);
        }
    }

    fn write_u32(&mut self, value: u32) {
        for byte in value.to_le_bytes() {
            self.write_byte(byte);
        }
    }

    fn write_u64(&mut self, value: u64) {
        for byte in value.to_le_bytes() {
            self.write_byte(byte);
        }
    }

    fn finish(self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests;
