use std::collections::BTreeSet;

use crate::views::harmony_studio_ui::copy::{
    COPY_FUNC_BORROWED, COPY_FUNC_DOMINANT, COPY_FUNC_SECONDARY_DOMINANT, COPY_FUNC_SUBDOMINANT,
    COPY_FUNC_TONIC, COPY_MODE_MAJOR, COPY_MODE_MINOR, COPY_PLAY_MODE_ARP, COPY_PLAY_MODE_BLOCK,
    COPY_PLAY_MODE_RHYTHM, COPY_PLAY_MODE_STRUM, COPY_QUALITY_AUGMENTED, COPY_QUALITY_DIMINISHED,
    COPY_QUALITY_DOMINANT7, COPY_QUALITY_HALF_DIM7, COPY_QUALITY_MAJOR, COPY_QUALITY_MAJOR7,
    COPY_QUALITY_MINOR, COPY_QUALITY_MINOR7, COPY_QUALITY_NINTH, COPY_QUALITY_SUS2,
    COPY_QUALITY_SUS4,
};
use crate::views::studio_theme::preset::StudioThemeId;

pub const CHORD_PAD_COUNT: usize = 16;
pub const CIRCLE_FIFTHS_COUNT: usize = 12;
pub const VOICING_MIN_MIDI: u8 = 48;
pub const VOICING_MAX_MIDI: u8 = 79;
pub const MAX_RECENT_PROGRESSION: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PitchClass {
    #[default]
    C,
    Cs,
    D,
    Ds,
    E,
    F,
    Fs,
    G,
    Gs,
    A,
    As,
    B,
}

impl PitchClass {
    pub const ALL: [Self; 12] = [
        Self::C,
        Self::Cs,
        Self::D,
        Self::Ds,
        Self::E,
        Self::F,
        Self::Fs,
        Self::G,
        Self::Gs,
        Self::A,
        Self::As,
        Self::B,
    ];

    pub const CIRCLE_OF_FIFTHS_MAJOR: [Self; 12] = [
        Self::C,
        Self::G,
        Self::D,
        Self::A,
        Self::E,
        Self::B,
        Self::Fs,
        Self::Cs,
        Self::Gs,
        Self::Ds,
        Self::As,
        Self::F,
    ];

    pub const fn semitone(self) -> u8 {
        match self {
            Self::C => 0,
            Self::Cs => 1,
            Self::D => 2,
            Self::Ds => 3,
            Self::E => 4,
            Self::F => 5,
            Self::Fs => 6,
            Self::G => 7,
            Self::Gs => 8,
            Self::A => 9,
            Self::As => 10,
            Self::B => 11,
        }
    }

    pub const fn from_semitone(semitone: u8) -> Self {
        Self::ALL[(semitone % 12) as usize]
    }

    pub const fn transpose(self, semitones: i8) -> Self {
        let shifted = (self.semitone() as i16 + semitones as i16).rem_euclid(12) as u8;
        Self::from_semitone(shifted)
    }

    pub const fn fifth_index(self) -> usize {
        (self.semitone() as usize * 7) % 12
    }

    pub const fn from_fifth_index(index: usize) -> Self {
        Self::CIRCLE_OF_FIFTHS_MAJOR[index % 12]
    }

    pub const fn relative_minor(self) -> Self {
        self.transpose(-3)
    }

    pub const fn relative_major(self) -> Self {
        self.transpose(3)
    }

    pub const fn symbol_flat_friendly(self) -> &'static str {
        match self {
            Self::C => "C",
            Self::Cs => "Db",
            Self::D => "D",
            Self::Ds => "Eb",
            Self::E => "E",
            Self::F => "F",
            Self::Fs => "F#",
            Self::G => "G",
            Self::Gs => "Ab",
            Self::A => "A",
            Self::As => "Bb",
            Self::B => "B",
        }
    }

    pub const fn symbol_minor_ring(self) -> &'static str {
        match self {
            Self::C => "Cm",
            Self::Cs => "C#m",
            Self::D => "Dm",
            Self::Ds => "Ebm",
            Self::E => "Em",
            Self::F => "Fm",
            Self::Fs => "F#m",
            Self::G => "Gm",
            Self::Gs => "G#m",
            Self::A => "Am",
            Self::As => "Bbm",
            Self::B => "Bm",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum KeyMode {
    #[default]
    Major,
    Minor,
}

impl KeyMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Major => COPY_MODE_MAJOR,
            Self::Minor => COPY_MODE_MINOR,
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::Major => Self::Minor,
            Self::Minor => Self::Major,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct KeySignature {
    pub tonic: PitchClass,
    pub mode: KeyMode,
}

impl KeySignature {
    pub const fn new(tonic: PitchClass, mode: KeyMode) -> Self {
        Self { tonic, mode }
    }

    pub const fn major_ring_index(self) -> usize {
        match self.mode {
            KeyMode::Major => self.tonic.fifth_index(),
            KeyMode::Minor => self.tonic.relative_major().fifth_index(),
        }
    }

    pub fn all_24_keys() -> [Self; 24] {
        let mut out = [Self::new(PitchClass::C, KeyMode::Major); 24];
        let mut i = 0;
        while i < 12 {
            let major_pc = PitchClass::from_fifth_index(i);
            out[i] = Self::new(major_pc, KeyMode::Major);
            out[12 + i] = Self::new(major_pc.relative_minor(), KeyMode::Minor);
            i += 1;
        }
        out
    }

    pub fn diatonic_fifth_indices(self) -> BTreeSet<usize> {
        let center = self.major_ring_index();
        let mut set = BTreeSet::new();
        set.insert((center + 11) % 12);
        set.insert(center);
        set.insert((center + 1) % 12);
        set
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ChordQuality {
    #[default]
    Major,
    Minor,
    Augmented,
    Diminished,
    Sus2,
    Sus4,
    Major7,
    Minor7,
    Dominant7,
    HalfDiminished7,
    Ninth,
}

impl ChordQuality {
    pub const fn intervals(self) -> &'static [u8] {
        match self {
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Augmented => &[0, 4, 8],
            Self::Diminished => &[0, 3, 6],
            Self::Sus2 => &[0, 2, 7],
            Self::Sus4 => &[0, 5, 7],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Dominant7 => &[0, 4, 7, 10],
            Self::HalfDiminished7 => &[0, 3, 6, 10],
            Self::Ninth => &[0, 4, 7, 10, 14],
        }
    }

    pub const fn symbol_suffix(self) -> &'static str {
        match self {
            Self::Major => "",
            Self::Minor => "m",
            Self::Augmented => "aug",
            Self::Diminished => "dim",
            Self::Sus2 => "sus2",
            Self::Sus4 => "sus4",
            Self::Major7 => "maj7",
            Self::Minor7 => "m7",
            Self::Dominant7 => "7",
            Self::HalfDiminished7 => "m7b5",
            Self::Ninth => "9",
        }
    }

    pub const fn zh_name(self) -> &'static str {
        match self {
            Self::Major => COPY_QUALITY_MAJOR,
            Self::Minor => COPY_QUALITY_MINOR,
            Self::Augmented => COPY_QUALITY_AUGMENTED,
            Self::Diminished => COPY_QUALITY_DIMINISHED,
            Self::Sus2 => COPY_QUALITY_SUS2,
            Self::Sus4 => COPY_QUALITY_SUS4,
            Self::Major7 => COPY_QUALITY_MAJOR7,
            Self::Minor7 => COPY_QUALITY_MINOR7,
            Self::Dominant7 => COPY_QUALITY_DOMINANT7,
            Self::HalfDiminished7 => COPY_QUALITY_HALF_DIM7,
            Self::Ninth => COPY_QUALITY_NINTH,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum HarmonicFunction {
    #[default]
    Tonic,
    Subdominant,
    Dominant,
    Borrowed,
    SecondaryDominant,
}

impl HarmonicFunction {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Tonic => COPY_FUNC_TONIC,
            Self::Subdominant => COPY_FUNC_SUBDOMINANT,
            Self::Dominant => COPY_FUNC_DOMINANT,
            Self::Borrowed => COPY_FUNC_BORROWED,
            Self::SecondaryDominant => COPY_FUNC_SECONDARY_DOMINANT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PadPlayMode {
    #[default]
    BlockChord,
    Arpeggio,
    Strum,
    RhythmPattern,
}

impl PadPlayMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::BlockChord => COPY_PLAY_MODE_BLOCK,
            Self::Arpeggio => COPY_PLAY_MODE_ARP,
            Self::Strum => COPY_PLAY_MODE_STRUM,
            Self::RhythmPattern => COPY_PLAY_MODE_RHYTHM,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::BlockChord => Self::Arpeggio,
            Self::Arpeggio => Self::Strum,
            Self::Strum => Self::RhythmPattern,
            Self::RhythmPattern => Self::BlockChord,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct HarmonyChordSpec {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub inversion: u8,
    pub slash_bass: Option<PitchClass>,
}

impl HarmonyChordSpec {
    pub const fn new(root: PitchClass, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            inversion: 0,
            slash_bass: None,
        }
    }

    pub fn symbol(&self) -> String {
        let base = format!(
            "{}{}",
            self.root.symbol_flat_friendly(),
            self.quality.symbol_suffix()
        );
        match self.slash_bass {
            Some(bass) => format!("{base}/{}", bass.symbol_flat_friendly()),
            None => base,
        }
    }

    pub fn zh_subtitle(&self) -> String {
        match self.slash_bass {
            Some(bass) => format!(
                "{}（低音 {}）",
                self.quality.zh_name(),
                bass.symbol_flat_friendly()
            ),
            None => self.quality.zh_name().to_string(),
        }
    }

    pub fn target_pitch_classes(&self) -> Vec<u8> {
        let mut pcs = Vec::new();
        for &interval in self.quality.intervals().iter().take(4) {
            let pc = (self.root.semitone() + interval) % 12;
            if !pcs.contains(&pc) {
                pcs.push(pc);
            }
        }
        if pcs.len() < 4 {
            pcs.push(self.root.semitone());
        }
        pcs
    }

    pub fn default_voicing(&self) -> Vec<u8> {
        let base_root = 60 + self.root.semitone();
        let mut notes: Vec<u8> = self
            .quality
            .intervals()
            .iter()
            .take(4)
            .map(|&iv| base_root + iv)
            .collect();
        if notes.len() < 4 {
            notes.push(base_root + 12);
        }
        for _ in 0..(self.inversion % notes.len() as u8) {
            if let Some(first) = notes.first().copied() {
                notes.remove(0);
                notes.push(first.saturating_add(12));
            }
        }
        notes.sort_unstable();
        notes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VoiceLeadingLink {
    pub from_midi: u8,
    pub to_midi: u8,
    pub semitone_delta: i8,
    pub is_common_tone: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingSummary {
    pub prev_voicing: Vec<u8>,
    pub curr_voicing: Vec<u8>,
    pub links: Vec<VoiceLeadingLink>,
    pub total_semitone_distance: u32,
    pub common_tones: u8,
    pub avoided_parallels: bool,
}

fn count_parallel_fifths_and_octaves(prev: &[u8], curr: &[u8]) -> (u32, u32) {
    let n = prev.len().min(curr.len());
    let mut p5 = 0u32;
    let mut p8 = 0u32;
    for i in 0..n {
        for j in (i + 1)..n {
            let dp_i = curr[i] as i16 - prev[i] as i16;
            let dp_j = curr[j] as i16 - prev[j] as i16;
            let same_dir = (dp_i > 0 && dp_j > 0) || (dp_i < 0 && dp_j < 0);
            if !same_dir {
                continue;
            }
            let prev_int = prev[j].abs_diff(prev[i]) % 12;
            let curr_int = curr[j].abs_diff(curr[i]) % 12;
            if prev_int == 7 && curr_int == 7 {
                p5 += 1;
            }
            if prev_int == 0 && curr_int == 0 {
                p8 += 1;
            }
        }
    }
    (p5, p8)
}

fn nearest_midi_for_pc(target: u8, pc: u8) -> u8 {
    let mut best = VOICING_MIN_MIDI;
    let mut best_dist = u8::MAX;
    let mut m = VOICING_MIN_MIDI;
    while m <= VOICING_MAX_MIDI {
        if m % 12 == pc {
            let d = m.abs_diff(target);
            if d < best_dist {
                best_dist = d;
                best = m;
            }
        }
        m += 1;
    }
    best
}

pub fn solve_voice_leading(prev_voicing: &[u8], chord: &HarmonyChordSpec) -> VoiceLeadingSummary {
    let default_v = chord.default_voicing();
    if prev_voicing.is_empty() {
        let links = default_v
            .iter()
            .map(|&m| VoiceLeadingLink {
                from_midi: m,
                to_midi: m,
                semitone_delta: 0,
                is_common_tone: true,
            })
            .collect();
        return VoiceLeadingSummary {
            prev_voicing: default_v.clone(),
            curr_voicing: default_v,
            links,
            total_semitone_distance: 0,
            common_tones: 4,
            avoided_parallels: true,
        };
    }

    let pcs = chord.target_pitch_classes();
    let voice_count = prev_voicing.len().min(4);
    let mut base_candidate = Vec::with_capacity(voice_count);
    for (idx, &prev_m) in prev_voicing.iter().take(voice_count).enumerate() {
        let pc = pcs[idx % pcs.len()];
        base_candidate.push(nearest_midi_for_pc(prev_m, pc));
    }

    let mut candidates: Vec<Vec<u8>> = Vec::new();
    let rotations = pcs.len().max(1);
    for rot in 0..rotations {
        let mut cand = Vec::with_capacity(voice_count);
        for (idx, &prev_m) in prev_voicing.iter().take(voice_count).enumerate() {
            let pc = pcs[(idx + rot) % pcs.len()];
            cand.push(nearest_midi_for_pc(prev_m, pc));
        }
        cand.sort_unstable();
        candidates.push(cand.clone());

        for shift_voice in 0..voice_count {
            let mut shifted_up = cand.clone();
            if shifted_up[shift_voice] + 12 <= VOICING_MAX_MIDI {
                shifted_up[shift_voice] += 12;
                shifted_up.sort_unstable();
                candidates.push(shifted_up);
            }
            let mut shifted_dn = cand.clone();
            if shifted_dn[shift_voice] >= VOICING_MIN_MIDI + 12 {
                shifted_dn[shift_voice] -= 12;
                shifted_dn.sort_unstable();
                candidates.push(shifted_dn);
            }
        }
    }
    candidates.push(base_candidate);
    candidates.push(default_v);

    let mut best_voicing = candidates[0].clone();
    let mut best_cost = i32::MAX;
    let mut best_avoided = true;

    for cand in candidates {
        if cand.len() != voice_count {
            continue;
        }
        let mut dist = 0i32;
        let mut common = 0i32;
        let mut leap_count = 0i32;
        for i in 0..voice_count {
            let d = prev_voicing[i].abs_diff(cand[i]) as i32;
            dist += d;
            if d == 0 {
                common += 1;
            }
            if d > 7 {
                leap_count += 1;
            }
        }
        let (p5, p8) = count_parallel_fifths_and_octaves(prev_voicing, &cand);
        let cost = dist * 10 + (p5 as i32) * 80 + (p8 as i32) * 100 + leap_count * 25 - common * 6;
        if cost < best_cost {
            best_cost = cost;
            best_avoided = p5 == 0 && p8 == 0;
            best_voicing = cand;
        }
    }

    let mut links = Vec::with_capacity(voice_count);
    let mut total_dist = 0u32;
    let mut common_tones = 0u8;
    for i in 0..voice_count {
        let from = prev_voicing[i];
        let to = best_voicing[i];
        let delta = (to as i16 - from as i16).clamp(i8::MIN as i16, i8::MAX as i16) as i8;
        let is_common = from == to;
        if is_common {
            common_tones = common_tones.saturating_add(1);
        }
        total_dist = total_dist.saturating_add(from.abs_diff(to) as u32);
        links.push(VoiceLeadingLink {
            from_midi: from,
            to_midi: to,
            semitone_delta: delta,
            is_common_tone: is_common,
        });
    }

    VoiceLeadingSummary {
        prev_voicing: prev_voicing.iter().take(voice_count).copied().collect(),
        curr_voicing: best_voicing,
        links,
        total_semitone_distance: total_dist,
        common_tones,
        avoided_parallels: best_avoided,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordPadItem {
    pub index: usize,
    pub chord: HarmonyChordSpec,
    pub function: HarmonicFunction,
    pub roman_numeral: String,
    pub play_mode: PadPlayMode,
    pub last_semitone_distance: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonyStudioAction {
    TriggerPad(usize),
    CyclePadPlayMode(usize),
    SelectKey(KeySignature),
    ToggleKeyMode,
    SetTheme(StudioThemeId),
    ResetVoiceLeading,
}

pub fn build_pad_bank_for_key(key: KeySignature) -> [ChordPadItem; CHORD_PAD_COUNT] {
    let t = key.tonic;
    let defs: [(i8, ChordQuality, HarmonicFunction, &str, PadPlayMode); CHORD_PAD_COUNT] =
        match key.mode {
            KeyMode::Major => [
                (
                    0,
                    ChordQuality::Major,
                    HarmonicFunction::Tonic,
                    "I",
                    PadPlayMode::BlockChord,
                ),
                (
                    9,
                    ChordQuality::Minor,
                    HarmonicFunction::Tonic,
                    "vi",
                    PadPlayMode::BlockChord,
                ),
                (
                    4,
                    ChordQuality::Minor,
                    HarmonicFunction::Tonic,
                    "iii",
                    PadPlayMode::Arpeggio,
                ),
                (
                    0,
                    ChordQuality::Major7,
                    HarmonicFunction::Tonic,
                    "Imaj7",
                    PadPlayMode::Strum,
                ),
                (
                    5,
                    ChordQuality::Major,
                    HarmonicFunction::Subdominant,
                    "IV",
                    PadPlayMode::BlockChord,
                ),
                (
                    2,
                    ChordQuality::Minor,
                    HarmonicFunction::Subdominant,
                    "ii",
                    PadPlayMode::BlockChord,
                ),
                (
                    5,
                    ChordQuality::Major7,
                    HarmonicFunction::Subdominant,
                    "IVmaj7",
                    PadPlayMode::Arpeggio,
                ),
                (
                    2,
                    ChordQuality::Minor7,
                    HarmonicFunction::Subdominant,
                    "ii7",
                    PadPlayMode::RhythmPattern,
                ),
                (
                    7,
                    ChordQuality::Major,
                    HarmonicFunction::Dominant,
                    "V",
                    PadPlayMode::BlockChord,
                ),
                (
                    7,
                    ChordQuality::Dominant7,
                    HarmonicFunction::Dominant,
                    "V7",
                    PadPlayMode::RhythmPattern,
                ),
                (
                    11,
                    ChordQuality::HalfDiminished7,
                    HarmonicFunction::Dominant,
                    "vii°7",
                    PadPlayMode::Arpeggio,
                ),
                (
                    7,
                    ChordQuality::Sus4,
                    HarmonicFunction::Dominant,
                    "Vsus4",
                    PadPlayMode::Strum,
                ),
                (
                    8,
                    ChordQuality::Major,
                    HarmonicFunction::Borrowed,
                    "bVI",
                    PadPlayMode::Strum,
                ),
                (
                    10,
                    ChordQuality::Major,
                    HarmonicFunction::Borrowed,
                    "bVII",
                    PadPlayMode::RhythmPattern,
                ),
                (
                    5,
                    ChordQuality::Minor,
                    HarmonicFunction::Borrowed,
                    "iv",
                    PadPlayMode::BlockChord,
                ),
                (
                    4,
                    ChordQuality::Dominant7,
                    HarmonicFunction::SecondaryDominant,
                    "V7/vi",
                    PadPlayMode::Arpeggio,
                ),
            ],
            KeyMode::Minor => [
                (
                    0,
                    ChordQuality::Minor,
                    HarmonicFunction::Tonic,
                    "i",
                    PadPlayMode::BlockChord,
                ),
                (
                    3,
                    ChordQuality::Major,
                    HarmonicFunction::Tonic,
                    "bIII",
                    PadPlayMode::BlockChord,
                ),
                (
                    0,
                    ChordQuality::Minor7,
                    HarmonicFunction::Tonic,
                    "i7",
                    PadPlayMode::Arpeggio,
                ),
                (
                    8,
                    ChordQuality::Major7,
                    HarmonicFunction::Tonic,
                    "bVImaj7",
                    PadPlayMode::Strum,
                ),
                (
                    5,
                    ChordQuality::Minor,
                    HarmonicFunction::Subdominant,
                    "iv",
                    PadPlayMode::BlockChord,
                ),
                (
                    2,
                    ChordQuality::HalfDiminished7,
                    HarmonicFunction::Subdominant,
                    "ii°7",
                    PadPlayMode::BlockChord,
                ),
                (
                    5,
                    ChordQuality::Minor7,
                    HarmonicFunction::Subdominant,
                    "iv7",
                    PadPlayMode::Arpeggio,
                ),
                (
                    8,
                    ChordQuality::Major,
                    HarmonicFunction::Subdominant,
                    "bVI",
                    PadPlayMode::RhythmPattern,
                ),
                (
                    7,
                    ChordQuality::Dominant7,
                    HarmonicFunction::Dominant,
                    "V7",
                    PadPlayMode::BlockChord,
                ),
                (
                    10,
                    ChordQuality::Major,
                    HarmonicFunction::Dominant,
                    "bVII",
                    PadPlayMode::RhythmPattern,
                ),
                (
                    7,
                    ChordQuality::Minor,
                    HarmonicFunction::Dominant,
                    "v",
                    PadPlayMode::Arpeggio,
                ),
                (
                    7,
                    ChordQuality::Sus4,
                    HarmonicFunction::Dominant,
                    "Vsus4",
                    PadPlayMode::Strum,
                ),
                (
                    5,
                    ChordQuality::Major,
                    HarmonicFunction::Borrowed,
                    "IV",
                    PadPlayMode::Strum,
                ),
                (
                    0,
                    ChordQuality::Major,
                    HarmonicFunction::Borrowed,
                    "I",
                    PadPlayMode::RhythmPattern,
                ),
                (
                    1,
                    ChordQuality::Major,
                    HarmonicFunction::Borrowed,
                    "bII",
                    PadPlayMode::BlockChord,
                ),
                (
                    2,
                    ChordQuality::Dominant7,
                    HarmonicFunction::SecondaryDominant,
                    "V7/V",
                    PadPlayMode::Arpeggio,
                ),
            ],
        };

    std::array::from_fn(|idx| {
        let (semi, quality, function, roman, play_mode) = defs[idx];
        ChordPadItem {
            index: idx,
            chord: HarmonyChordSpec::new(t.transpose(semi), quality),
            function,
            roman_numeral: roman.to_string(),
            play_mode,
            last_semitone_distance: None,
        }
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarmonyStudioState {
    pub theme_id: StudioThemeId,
    pub key: KeySignature,
    pub pads: [ChordPadItem; CHORD_PAD_COUNT],
    pub active_pad_index: Option<usize>,
    pub hovered_pad_index: Option<usize>,
    pub last_voice_leading: VoiceLeadingSummary,
    pub recent_progression: Vec<usize>,
}

impl Default for HarmonyStudioState {
    fn default() -> Self {
        Self::new(StudioThemeId::MidnightStudio)
    }
}

impl HarmonyStudioState {
    pub fn new(theme_id: StudioThemeId) -> Self {
        let key = KeySignature::new(PitchClass::C, KeyMode::Major);
        let pads = build_pad_bank_for_key(key);
        let initial_voicing = pads[0].chord.default_voicing();
        let initial_vl = solve_voice_leading(&initial_voicing, &pads[0].chord);
        let mut state = Self {
            theme_id,
            key,
            pads,
            active_pad_index: Some(0),
            hovered_pad_index: None,
            last_voice_leading: initial_vl,
            recent_progression: vec![0],
        };
        state.apply_action(HarmonyStudioAction::TriggerPad(1));
        state.apply_action(HarmonyStudioAction::TriggerPad(4));
        state.apply_action(HarmonyStudioAction::TriggerPad(9));
        state
    }

    pub fn active_pad(&self) -> Option<&ChordPadItem> {
        self.active_pad_index.and_then(|idx| self.pads.get(idx))
    }

    pub fn apply_action(&mut self, action: HarmonyStudioAction) {
        match action {
            HarmonyStudioAction::TriggerPad(idx) => {
                if idx >= CHORD_PAD_COUNT {
                    return;
                }
                let chord = self.pads[idx].chord;
                let summary = solve_voice_leading(&self.last_voice_leading.curr_voicing, &chord);
                self.pads[idx].last_semitone_distance = Some(summary.total_semitone_distance);
                self.active_pad_index = Some(idx);
                self.last_voice_leading = summary;
                self.recent_progression.push(idx);
                if self.recent_progression.len() > MAX_RECENT_PROGRESSION {
                    let overflow = self.recent_progression.len() - MAX_RECENT_PROGRESSION;
                    self.recent_progression.drain(0..overflow);
                }
            }
            HarmonyStudioAction::CyclePadPlayMode(idx) => {
                if let Some(pad) = self.pads.get_mut(idx) {
                    pad.play_mode = pad.play_mode.next();
                }
            }
            HarmonyStudioAction::SelectKey(new_key) => {
                self.key = new_key;
                self.pads = build_pad_bank_for_key(new_key);
                let root_voicing = self.pads[0].chord.default_voicing();
                self.last_voice_leading = solve_voice_leading(&root_voicing, &self.pads[0].chord);
                self.active_pad_index = Some(0);
                self.recent_progression.clear();
                self.recent_progression.push(0);
            }
            HarmonyStudioAction::ToggleKeyMode => {
                let toggled = KeySignature::new(self.key.tonic, self.key.mode.toggled());
                self.apply_action(HarmonyStudioAction::SelectKey(toggled));
            }
            HarmonyStudioAction::SetTheme(theme_id) => {
                self.theme_id = theme_id;
            }
            HarmonyStudioAction::ResetVoiceLeading => {
                let idx = self.active_pad_index.unwrap_or(0).min(CHORD_PAD_COUNT - 1);
                let default_v = self.pads[idx].chord.default_voicing();
                self.last_voice_leading = solve_voice_leading(&default_v, &self.pads[idx].chord);
                for pad in &mut self.pads {
                    pad.last_semitone_distance = None;
                }
                self.recent_progression.clear();
                self.recent_progression.push(idx);
            }
        }
    }
}
