use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;

const OCTAVE: u8 = 12;
const MAX_MIDI: u8 = 127;
const PITCH_NAMES: [&str; 12] = [
    "C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B",
];
const PITCH_ZH: [&str; 12] = [
    "C音", "升C音", "D音", "降E音", "E音", "F音", "升F音", "G音", "降A音", "A音", "降B音", "B音",
];

#[derive(Debug, Clone, PartialEq)]
pub enum VoicingSpecError {
    EmptyInput(&'static str),
    MidiNoteOutOfRange(u8),
    InvalidRegisterBounds(u8, u8),
    InsufficientVoices(VoicingLayout, usize, usize),
    InversionOutOfRange(u8, u8),
    NoValidVoicing(String),
    InvalidVelocityRange(u8, u8),
    InvalidStrumConfig(String),
}

impl fmt::Display for VoicingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput(c) => write!(f, "{}不能为空", c),
            Self::MidiNoteOutOfRange(n) => write!(f, "MIDI 音高 {} 超出合法范围（0 至 127）", n),
            Self::InvalidRegisterBounds(lo, hi) => write!(f, "音域边界无效：{}..={}", lo, hi),
            Self::InsufficientVoices(ly, g, n) => {
                write!(
                    f,
                    "排列“{}”需 {} 声部，当前 {} 声部",
                    ly.chinese_name(),
                    n,
                    g
                )
            }
            Self::InversionOutOfRange(i, m) => write!(f, "转位 {} 超出上限 {}", i, m),
            Self::NoValidVoicing(m) => write!(f, "无法构建声部：{}", m),
            Self::InvalidVelocityRange(lo, hi) => write!(f, "力度分层范围无效：{}..={}", lo, hi),
            Self::InvalidStrumConfig(m) => write!(f, "微扫弦配置无效：{}", m),
        }
    }
}

impl std::error::Error for VoicingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PitchClass {
    C = 0,
    CSharp = 1,
    D = 2,
    DSharp = 3,
    E = 4,
    F = 5,
    FSharp = 6,
    G = 7,
    GSharp = 8,
    A = 9,
    ASharp = 10,
    B = 11,
}

fn all_pcs() -> [PitchClass; 12] {
    use PitchClass::*;
    [C, CSharp, D, DSharp, E, F, FSharp, G, GSharp, A, ASharp, B]
}

impl PitchClass {
    pub fn from_semitone(v: u8) -> Self {
        all_pcs()[(v % OCTAVE) as usize]
    }
    pub fn from_midi(n: u8) -> Result<Self, VoicingSpecError> {
        if n > MAX_MIDI {
            Err(VoicingSpecError::MidiNoteOutOfRange(n))
        } else {
            Ok(Self::from_semitone(n))
        }
    }
    pub fn as_semitone(self) -> u8 {
        self as u8
    }
    pub fn transpose(self, st: i8) -> Self {
        Self::from_semitone((i16::from(self as u8) + i16::from(st)).rem_euclid(12) as u8)
    }
    pub fn name(self) -> &'static str {
        PITCH_NAMES[self as usize]
    }
    pub fn chinese_name(self) -> &'static str {
        PITCH_ZH[self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    Augmented,
    Sus2,
    Sus4,
    Major7,
    Dominant7,
    Minor7,
    HalfDiminished7,
    Diminished7,
    Add9,
    Major9,
    Dominant9,
    Minor9,
    Dominant13,
}

fn all_qualities() -> [ChordQuality; 16] {
    use ChordQuality::*;
    [
        Major,
        Minor,
        Diminished,
        Augmented,
        Sus2,
        Sus4,
        Major7,
        Dominant7,
        Minor7,
        HalfDiminished7,
        Diminished7,
        Add9,
        Major9,
        Dominant9,
        Minor9,
        Dominant13,
    ]
}

impl ChordQuality {
    fn meta(self) -> (&'static [u8], &'static str, &'static str) {
        match self {
            Self::Major => (&[0, 4, 7], "", "大三和弦"),
            Self::Minor => (&[0, 3, 7], "m", "小三和弦"),
            Self::Diminished => (&[0, 3, 6], "dim", "减三和弦"),
            Self::Augmented => (&[0, 4, 8], "aug", "增三和弦"),
            Self::Sus2 => (&[0, 2, 7], "sus2", "挂二和弦"),
            Self::Sus4 => (&[0, 5, 7], "sus4", "挂四和弦"),
            Self::Major7 => (&[0, 4, 7, 11], "maj7", "大七和弦"),
            Self::Dominant7 => (&[0, 4, 7, 10], "7", "属七和弦"),
            Self::Minor7 => (&[0, 3, 7, 10], "m7", "小七和弦"),
            Self::HalfDiminished7 => (&[0, 3, 6, 10], "m7b5", "半减七和弦"),
            Self::Diminished7 => (&[0, 3, 6, 9], "dim7", "减七和弦"),
            Self::Add9 => (&[0, 4, 7, 14], "add9", "加九大三和弦"),
            Self::Major9 => (&[0, 4, 7, 11, 14], "maj9", "大九和弦"),
            Self::Dominant9 => (&[0, 4, 7, 10, 14], "9", "属九和弦"),
            Self::Minor9 => (&[0, 3, 7, 10, 14], "m9", "小九和弦"),
            Self::Dominant13 => (&[0, 4, 7, 10, 14, 21], "13", "属十三和弦"),
        }
    }
    pub fn intervals(self) -> &'static [u8] {
        self.meta().0
    }
    pub fn symbol_suffix(self) -> &'static str {
        self.meta().1
    }
    pub fn chinese_label(self) -> &'static str {
        self.meta().2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TensionKind {
    Flat9,
    Natural9,
    Sharp9,
    Sharp11,
    Natural13,
}

impl TensionKind {
    fn meta(self) -> (u8, &'static str) {
        match self {
            Self::Flat9 => (13, "b9"),
            Self::Natural9 => (14, "9"),
            Self::Sharp9 => (15, "#9"),
            Self::Sharp11 => (18, "#11"),
            Self::Natural13 => (21, "13"),
        }
    }
    pub fn interval_semitones(self) -> u8 {
        self.meta().0
    }
    pub fn label(self) -> &'static str {
        self.meta().1
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSpec {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass: Option<PitchClass>,
    pub tensions: BTreeSet<TensionKind>,
    pub omit_fifth: bool,
}

impl ChordSpec {
    pub fn new(root: PitchClass, quality: ChordQuality) -> Self {
        Self {
            root,
            quality,
            bass: None,
            tensions: BTreeSet::new(),
            omit_fifth: false,
        }
    }
    pub fn with_bass(mut self, bass: PitchClass) -> Self {
        self.bass = Some(bass);
        self
    }
    pub fn with_tension(mut self, t: TensionKind) -> Self {
        self.tensions.insert(t);
        self
    }
    pub fn with_omit_fifth(mut self) -> Self {
        self.omit_fifth = true;
        self
    }

    pub fn effective_intervals(&self) -> Vec<u8> {
        let mut out: BTreeSet<u8> = self
            .quality
            .intervals()
            .iter()
            .copied()
            .filter(|iv| !self.omit_fifth || !matches!(iv % OCTAVE, 6..=8))
            .collect();
        out.extend(self.tensions.iter().map(|t| t.interval_semitones()));
        if out.is_empty() {
            out.insert(0);
        }
        out.into_iter().collect()
    }

    pub fn format_symbol(&self) -> String {
        let mut out = format!("{}{}", self.root.name(), self.quality.symbol_suffix());
        if !self.tensions.is_empty() {
            let ls: Vec<&str> = self.tensions.iter().map(|t| t.label()).collect();
            out.push_str(&format!("({})", ls.join(",")));
        }
        if let Some(b) = self.bass.filter(|&b| b != self.root) {
            out.push_str(&format!("/{}", b.name()));
        }
        out
    }

    pub fn chinese_summary(&self) -> String {
        let mut s = format!(
            "{}{}",
            self.root.chinese_name(),
            self.quality.chinese_label()
        );
        if !self.tensions.is_empty() {
            let ls: Vec<&str> = self.tensions.iter().map(|t| t.label()).collect();
            s.push_str(&format!("（附加延伸音：{}）", ls.join("、")));
        }
        if let Some(b) = self.bass.filter(|&b| b != self.root) {
            s.push_str(&format!("，低音指定为{}", b.chinese_name()));
        }
        s
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordRecognitionCandidate {
    pub root: PitchClass,
    pub quality: ChordQuality,
    pub bass: PitchClass,
    pub inversion: u8,
    pub confidence: u16,
    pub symbol: String,
    pub chinese_description: String,
}

pub fn recognize_chord(notes: &[u8]) -> Result<Vec<ChordRecognitionCandidate>, VoicingSpecError> {
    if notes.is_empty() {
        return Err(VoicingSpecError::EmptyInput("输入音符列表"));
    }
    let mut sorted = Vec::with_capacity(notes.len());
    for &n in notes {
        if n > MAX_MIDI {
            return Err(VoicingSpecError::MidiNoteOutOfRange(n));
        }
        sorted.push(n);
    }
    sorted.sort_unstable();
    let bass = PitchClass::from_semitone(sorted[0]);
    let in_pcs: BTreeSet<PitchClass> = sorted
        .iter()
        .map(|&n| PitchClass::from_semitone(n))
        .collect();
    let mut scored = Vec::new();
    for root in all_pcs() {
        for quality in all_qualities() {
            let ivs = quality.intervals();
            let tpl: BTreeSet<PitchClass> =
                ivs.iter().map(|&iv| root.transpose(iv as i8)).collect();
            let (matched, missing, extra) = (
                in_pcs.intersection(&tpl).count(),
                tpl.difference(&in_pcs).count(),
                in_pcs.difference(&tpl).count(),
            );
            if matched == 0 || (!in_pcs.contains(&root) && missing > 1) {
                continue;
            }
            let m = matched as i32;
            let raw = (m * 600) / (tpl.len() as i32).max(1)
                + (m * 350) / (in_pcs.len() as i32).max(1)
                + if bass == root { 50 } else { 0 }
                + if missing == 0 && extra == 0 { 40 } else { 0 }
                + if tpl.len() <= 4 { 10 } else { 0 }
                - (missing as i32) * 170
                - (extra as i32) * 190;
            let score = raw.clamp(0, 1000) as u16;
            if score < 350 {
                continue;
            }
            let inv = match ivs.iter().position(|&iv| root.transpose(iv as i8) == bass) {
                Some(p) => p as u8,
                None => 0,
            };
            let inv_txt = match inv {
                0 if bass == root => "原位",
                0 => "斜杠低音",
                1 => "第一转位",
                2 => "第二转位",
                3 => "第三转位",
                _ => "高阶转位",
            };
            let symbol = if bass == root {
                format!("{}{}", root.name(), quality.symbol_suffix())
            } else {
                format!("{}{}/{}", root.name(), quality.symbol_suffix(), bass.name())
            };
            let desc = format!(
                "{}{}（{}，匹配 {}/{}，置信度 {}%）",
                root.chinese_name(),
                quality.chinese_label(),
                inv_txt,
                matched,
                tpl.len(),
                score / 10
            );
            scored.push((
                (
                    u16::MAX - score,
                    missing,
                    extra,
                    bass != root,
                    root,
                    quality,
                ),
                ChordRecognitionCandidate {
                    root,
                    quality,
                    bass,
                    inversion: inv,
                    confidence: score,
                    symbol,
                    chinese_description: desc,
                },
            ));
        }
    }
    scored.sort_by_key(|(k, _)| *k);
    if scored.is_empty() {
        return Err(VoicingSpecError::EmptyInput("匹配和弦候选"));
    }
    Ok(scored.into_iter().map(|(_, c)| c).collect())
}

pub fn recognize_best_chord(notes: &[u8]) -> Result<ChordRecognitionCandidate, VoicingSpecError> {
    Ok(recognize_chord(notes)?.remove(0))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoicingLayout {
    Close,
    Drop2,
    Drop3,
    Drop2And4,
    Spread,
}

impl VoicingLayout {
    pub fn min_voices(self) -> usize {
        match self {
            Self::Close => 2,
            Self::Drop2 | Self::Spread => 3,
            Self::Drop3 | Self::Drop2And4 => 4,
        }
    }
    pub fn chinese_name(self) -> &'static str {
        match self {
            Self::Close => "密集排列（Close）",
            Self::Drop2 => "第二声部降八度（Drop 2）",
            Self::Drop3 => "第三声部降八度（Drop 3）",
            Self::Drop2And4 => "第二与第四声部降八度（Drop 2+4）",
            Self::Spread => "开放展开排列（Spread）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegisterBounds {
    pub min_midi: u8,
    pub max_midi: u8,
    pub max_total_span: u8,
}

impl RegisterBounds {
    pub fn new(min_midi: u8, max_midi: u8, max_total_span: u8) -> Result<Self, VoicingSpecError> {
        let b = Self {
            min_midi,
            max_midi,
            max_total_span,
        };
        b.validate()?;
        Ok(b)
    }
    pub fn piano_standard() -> Self {
        Self {
            min_midi: 36,
            max_midi: 84,
            max_total_span: 36,
        }
    }
    pub fn validate(&self) -> Result<(), VoicingSpecError> {
        if self.min_midi >= self.max_midi || self.max_midi > MAX_MIDI {
            Err(VoicingSpecError::InvalidRegisterBounds(
                self.min_midi,
                self.max_midi,
            ))
        } else {
            Ok(())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoicingConfig {
    pub layout: VoicingLayout,
    pub inversion: u8,
    pub register: RegisterBounds,
    pub target_center_midi: u8,
}

impl VoicingConfig {
    pub fn default_for_layout(layout: VoicingLayout) -> Self {
        Self {
            layout,
            inversion: 0,
            register: RegisterBounds::piano_standard(),
            target_center_midi: 60,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneratedVoicing {
    pub chord: ChordSpec,
    pub layout: VoicingLayout,
    pub inversion: u8,
    pub notes: Vec<u8>,
}

pub fn apply_inversion(sorted_notes: &[u8], inversion: u8) -> Result<Vec<u8>, VoicingSpecError> {
    if sorted_notes.is_empty() {
        return Err(VoicingSpecError::EmptyInput("转位音符列表"));
    }
    let max_inv = sorted_notes.len().saturating_sub(1) as u8;
    if inversion > max_inv {
        return Err(VoicingSpecError::InversionOutOfRange(inversion, max_inv));
    }
    let mut notes = sorted_notes.to_vec();
    notes.sort_unstable();
    for _ in 0..inversion {
        let mut raised = notes.remove(0);
        let top = match notes.last() {
            Some(&t) => t,
            None => raised,
        };
        while raised <= top {
            raised = raised
                .checked_add(OCTAVE)
                .ok_or(VoicingSpecError::MidiNoteOutOfRange(MAX_MIDI))?;
        }
        if raised > MAX_MIDI {
            return Err(VoicingSpecError::MidiNoteOutOfRange(raised));
        }
        notes.push(raised);
    }
    notes.sort_unstable();
    Ok(notes)
}

pub fn apply_layout(
    close_notes: &[u8],
    layout: VoicingLayout,
) -> Result<Vec<u8>, VoicingSpecError> {
    use VoicingLayout as VL;
    if close_notes.is_empty() {
        return Err(VoicingSpecError::EmptyInput("排列音符列表"));
    }
    let need = layout.min_voices();
    if close_notes.len() < need {
        return Err(VoicingSpecError::InsufficientVoices(
            layout,
            close_notes.len(),
            need,
        ));
    }
    let mut notes = close_notes.to_vec();
    notes.sort_unstable();
    let len = notes.len();
    let drops: &[usize] = match layout {
        VL::Close | VL::Spread => &[],
        VL::Drop2 => &[len - 2],
        VL::Drop3 => &[len - 3],
        VL::Drop2And4 => &[len - 2, len - 4],
    };
    for &idx in drops {
        if notes[idx] < OCTAVE {
            return Err(VoicingSpecError::MidiNoteOutOfRange(notes[idx]));
        }
        notes[idx] -= OCTAVE;
    }
    if layout == VL::Spread {
        if notes[0] >= OCTAVE {
            notes[0] -= OCTAVE;
        }
        for (i, p) in notes.iter_mut().enumerate().skip(1) {
            if i % 2 == 0 {
                if let Some(up) = p.checked_add(OCTAVE).filter(|&u| u <= MAX_MIDI) {
                    *p = up;
                }
            }
        }
    }
    notes.sort_unstable();
    notes.dedup();
    Ok(notes)
}

fn shift_oct(notes: &[u8], oct: i16, lo: u8, hi: u8) -> Option<Vec<u8>> {
    let d = oct * i16::from(OCTAVE);
    notes
        .iter()
        .map(|&n| {
            let v = i16::from(n) + d;
            (v >= i16::from(lo) && v <= i16::from(hi)).then_some(v as u8)
        })
        .collect()
}

fn mk_voicing(
    chord: &ChordSpec,
    layout: VoicingLayout,
    inv: u8,
    notes: Vec<u8>,
) -> GeneratedVoicing {
    GeneratedVoicing {
        chord: chord.clone(),
        layout,
        inversion: inv,
        notes,
    }
}

pub fn build_voicing(
    chord: &ChordSpec,
    cfg: &VoicingConfig,
) -> Result<GeneratedVoicing, VoicingSpecError> {
    cfg.register.validate()?;
    let base_root = 48 + chord.root.as_semitone();
    let mut close = Vec::new();
    for iv in chord.effective_intervals() {
        let p = base_root.saturating_add(iv);
        if p > MAX_MIDI {
            return Err(VoicingSpecError::MidiNoteOutOfRange(p));
        }
        close.push(p);
    }
    close.sort_unstable();
    let mut laid = apply_layout(&apply_inversion(&close, cfg.inversion)?, cfg.layout)?;
    if let Some(bpc) = chord.bass {
        let mut bn = (laid[0] / OCTAVE) * OCTAVE + bpc.as_semitone();
        while bn >= laid[0] && bn >= OCTAVE {
            bn -= OCTAVE;
        }
        if bn < laid[0] && !laid.contains(&bn) {
            laid.insert(0, bn);
        }
    }
    let fitted = (-5i16..=5i16)
        .filter_map(|o| shift_oct(&laid, o, cfg.register.min_midi, cfg.register.max_midi))
        .min_by_key(|v| {
            (v.iter().map(|&x| i32::from(x)).sum::<i32>() / (v.len() as i32)
                - i32::from(cfg.target_center_midi))
            .abs()
        })
        .ok_or_else(|| VoicingSpecError::NoValidVoicing(chord.format_symbol()))?;
    Ok(mk_voicing(chord, cfg.layout, cfg.inversion, fitted))
}

pub fn enumerate_candidate_voicings(
    chord: &ChordSpec,
    layouts: &[VoicingLayout],
    invs: &[u8],
    reg: &RegisterBounds,
) -> Vec<GeneratedVoicing> {
    let mut seen: BTreeSet<Vec<u8>> = BTreeSet::new();
    let mut out = Vec::new();
    for &layout in layouts {
        for &inv in invs {
            let cfg = VoicingConfig {
                layout,
                inversion: inv,
                register: *reg,
                target_center_midi: (reg.min_midi / 2) + (reg.max_midi / 2),
            };
            let Ok(base) = build_voicing(chord, &cfg) else {
                continue;
            };
            for oct in -2i16..=2i16 {
                if let Some(v) = shift_oct(&base.notes, oct, reg.min_midi, reg.max_midi) {
                    if v[v.len() - 1].saturating_sub(v[0]) <= reg.max_total_span
                        && seen.insert(v.clone())
                    {
                        out.push(mk_voicing(chord, layout, inv, v));
                    }
                }
            }
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceLeadingViolationKind {
    VoiceCrossing,
    ParallelFifth,
    ParallelOctave,
    HiddenParallel,
    ExcessiveLeap,
    OutOfRegister,
    SpanExceeded,
}

impl VoiceLeadingViolationKind {
    fn penalty(self) -> u32 {
        match self {
            Self::VoiceCrossing | Self::ParallelOctave => 40,
            Self::ParallelFifth => 35,
            Self::OutOfRegister | Self::SpanExceeded => 30,
            Self::ExcessiveLeap | Self::HiddenParallel => 18,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingViolation {
    pub kind: VoiceLeadingViolationKind,
    pub voices: (usize, usize),
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingConfig {
    pub register: RegisterBounds,
    pub prefer_common_tone_retention: bool,
    pub common_tone_bonus: u32,
    pub forbid_voice_crossing: bool,
    pub forbid_parallel_fifths: bool,
    pub forbid_parallel_octaves: bool,
    pub forbid_hidden_parallels: bool,
    pub max_single_voice_leap: u8,
    pub allowed_layouts: Vec<VoicingLayout>,
    pub allowed_inversions: Vec<u8>,
}

impl Default for VoiceLeadingConfig {
    fn default() -> Self {
        Self {
            register: RegisterBounds::piano_standard(),
            prefer_common_tone_retention: true,
            common_tone_bonus: 3,
            forbid_voice_crossing: true,
            forbid_parallel_fifths: true,
            forbid_parallel_octaves: true,
            forbid_hidden_parallels: false,
            max_single_voice_leap: 7,
            allowed_layouts: vec![
                VoicingLayout::Close,
                VoicingLayout::Drop2,
                VoicingLayout::Drop3,
            ],
            allowed_inversions: vec![0, 1, 2, 3],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceLeadingTransition {
    pub aligned_voices: usize,
    pub total_semitone_distance: u32,
    pub max_voice_leap: u8,
    pub common_tones_retained: Vec<u8>,
    pub violations: Vec<VoiceLeadingViolation>,
    pub weighted_cost: u32,
    pub smoothness_score: u16,
    pub chinese_diagnosis: String,
}

pub fn analyze_voice_leading(
    prev: &[u8],
    next: &[u8],
    cfg: &VoiceLeadingConfig,
) -> Result<VoiceLeadingTransition, VoicingSpecError> {
    use VoiceLeadingViolationKind as VK;
    if prev.is_empty() || next.is_empty() {
        return Err(VoicingSpecError::EmptyInput("声部进行音符"));
    }
    cfg.register.validate()?;
    for &n in prev.iter().chain(next.iter()) {
        if n > MAX_MIDI {
            return Err(VoicingSpecError::MidiNoteOutOfRange(n));
        }
    }
    let min_len = prev.len().min(next.len());
    let (mut common, mut viols) = (Vec::new(), Vec::new());
    let (mut dist, mut max_leap) = (0u32, 0u8);
    let mut push = |kind, voices, message| {
        viols.push(VoiceLeadingViolation {
            kind,
            voices,
            message,
        });
    };

    for (i, &n) in next.iter().enumerate() {
        if n < cfg.register.min_midi || n > cfg.register.max_midi {
            push(VK::OutOfRegister, (i, i), format!("声部{}越界", i + 1));
        }
        if i < min_len {
            let ad = n.abs_diff(prev[i]);
            dist += u32::from(ad);
            max_leap = max_leap.max(ad);
            if prev[i] == n {
                common.push(n);
            }
            if ad > cfg.max_single_voice_leap {
                push(
                    VK::ExcessiveLeap,
                    (i, i),
                    format!("声部{}跳进{}超限", i + 1, ad),
                );
            }
        }
    }
    let (mut lo_n, mut hi_n) = (next[0], next[0]);
    for &n in next {
        lo_n = lo_n.min(n);
        hi_n = hi_n.max(n);
    }
    if hi_n.saturating_sub(lo_n) > cfg.register.max_total_span {
        push(
            VK::SpanExceeded,
            (0, next.len().saturating_sub(1)),
            "总跨度超限".into(),
        );
    }
    for i in 0..min_len {
        for j in (i + 1)..min_len {
            let (pa, na, pb, nb) = (prev[i], next[i], prev[j], next[j]);
            let (da, db) = (i16::from(na) - i16::from(pa), i16::from(nb) - i16::from(pb));
            let crossed = (pa < pb && (na > nb || na > pb || nb < pa))
                || (pa > pb && (na < nb || na < pb || nb > pa));
            if cfg.forbid_voice_crossing && crossed {
                push(
                    VK::VoiceCrossing,
                    (i, j),
                    format!("声部{}与{}交叉", i + 1, j + 1),
                );
            }
            if (da > 0 && db > 0) || (da < 0 && db < 0) {
                let (piv, niv) = (pb.abs_diff(pa) % OCTAVE, nb.abs_diff(na) % OCTAVE);
                if cfg.forbid_parallel_fifths && piv == 7 && niv == 7 {
                    push(
                        VK::ParallelFifth,
                        (i, j),
                        format!("声部{}与{}平行五度", i + 1, j + 1),
                    );
                }
                if cfg.forbid_parallel_octaves && piv == 0 && niv == 0 {
                    push(
                        VK::ParallelOctave,
                        (i, j),
                        format!("声部{}与{}平行八度", i + 1, j + 1),
                    );
                }
                if cfg.forbid_hidden_parallels
                    && i == 0
                    && j + 1 == min_len
                    && piv != niv
                    && (niv == 0 || niv == 7)
                    && db.unsigned_abs() > 2
                {
                    push(VK::HiddenParallel, (i, j), "外声部隐伏平行".into());
                }
            }
        }
    }
    let pen: u32 = viols.iter().map(|v| v.kind.penalty()).sum();
    let bon = if cfg.prefer_common_tone_retention {
        (common.len() as u32) * cfg.common_tone_bonus
    } else {
        0
    };
    let cost = (dist + pen + (prev.len().abs_diff(next.len()) as u32) * 4).saturating_sub(bon);
    let score = (1000i32 - (dist as i32) * 18 - (viols.len() as i32) * 120
        + (common.len() as i32) * 45)
        .clamp(0, 1000) as u16;
    let prefix = if viols.is_empty() {
        "声部进行平滑无违规".to_string()
    } else {
        format!("声部进行存在 {} 项约束提示", viols.len())
    };
    let diag = format!(
        "{}：总距离 {} 半音，共同音 {} 个，评分 {}/1000",
        prefix,
        dist,
        common.len(),
        score
    );
    Ok(VoiceLeadingTransition {
        aligned_voices: min_len,
        total_semitone_distance: dist,
        max_voice_leap: max_leap,
        common_tones_retained: common,
        violations: viols,
        weighted_cost: cost,
        smoothness_score: score,
        chinese_diagnosis: diag,
    })
}

pub fn optimize_next_voicing(
    prev: &[u8],
    chord: &ChordSpec,
    cfg: &VoiceLeadingConfig,
) -> Result<(GeneratedVoicing, VoiceLeadingTransition), VoicingSpecError> {
    if prev.is_empty() {
        return Err(VoicingSpecError::EmptyInput("前置声部"));
    }
    if cfg.allowed_layouts.is_empty() || cfg.allowed_inversions.is_empty() {
        return Err(VoicingSpecError::EmptyInput("允许排列或转位列表"));
    }
    cfg.register.validate()?;
    let mut best: Option<(GeneratedVoicing, VoiceLeadingTransition)> = None;
    for cand in enumerate_candidate_voicings(
        chord,
        &cfg.allowed_layouts,
        &cfg.allowed_inversions,
        &cfg.register,
    ) {
        let tr = analyze_voice_leading(prev, &cand.notes, cfg)?;
        let k = (
            tr.weighted_cost,
            tr.total_semitone_distance,
            usize::MAX - tr.common_tones_retained.len(),
        );
        if best.as_ref().is_none_or(|(bv, bt)| {
            let bk = (
                bt.weighted_cost,
                bt.total_semitone_distance,
                usize::MAX - bt.common_tones_retained.len(),
            );
            k < bk || (k == bk && cand.notes < bv.notes)
        }) {
            best = Some((cand, tr));
        }
    }
    best.ok_or_else(|| VoicingSpecError::NoValidVoicing(chord.format_symbol()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptimizedProgression {
    pub voicings: Vec<GeneratedVoicing>,
    pub transitions: Vec<VoiceLeadingTransition>,
    pub total_weighted_cost: u32,
    pub total_semitone_distance: u32,
}

pub fn optimize_progression(
    chords: &[ChordSpec],
    cfg: &VoiceLeadingConfig,
) -> Result<OptimizedProgression, VoicingSpecError> {
    if chords.is_empty() {
        return Err(VoicingSpecError::EmptyInput("和弦进行序列"));
    }
    if cfg.allowed_layouts.is_empty() || cfg.allowed_inversions.is_empty() {
        return Err(VoicingSpecError::EmptyInput("允许排列或转位列表"));
    }
    cfg.register.validate()?;
    let mut layers = Vec::with_capacity(chords.len());
    for chord in chords {
        let cands = enumerate_candidate_voicings(
            chord,
            &cfg.allowed_layouts,
            &cfg.allowed_inversions,
            &cfg.register,
        );
        if cands.is_empty() {
            return Err(VoicingSpecError::NoValidVoicing(chord.format_symbol()));
        }
        layers.push(cands);
    }
    let steps = layers.len();
    let c2 = i32::from(cfg.register.min_midi) + i32::from(cfg.register.max_midi);
    let mut dp_cost = vec![
        layers[0]
            .iter()
            .map(|c| {
                let s: i32 = c.notes.iter().map(|&n| i32::from(n)).sum();
                ((s * 2) / (c.notes.len() as i32) - c2).unsigned_abs() / 4
            })
            .collect::<Vec<u32>>(),
    ];
    let mut dp_prev = vec![vec![None; layers[0].len()]];
    for s in 1..steps {
        let len = layers[s].len();
        let (mut costs, mut prevs) = (vec![u32::MAX; len], vec![None; len]);
        for (ci, cv) in layers[s].iter().enumerate() {
            for (pi, pv) in layers[s - 1].iter().enumerate() {
                if dp_cost[s - 1][pi] == u32::MAX {
                    continue;
                }
                let tr = analyze_voice_leading(&pv.notes, &cv.notes, cfg)?;
                let tot = dp_cost[s - 1][pi].saturating_add(tr.weighted_cost);
                if tot < costs[ci] {
                    costs[ci] = tot;
                    prevs[ci] = Some(pi);
                }
            }
        }
        dp_cost.push(costs);
        dp_prev.push(prevs);
    }
    let mut cur = 0usize;
    for (i, &c) in dp_cost[steps - 1].iter().enumerate() {
        if c < dp_cost[steps - 1][cur] {
            cur = i;
        }
    }
    let mut voicings = Vec::with_capacity(steps);
    let mut chosen = vec![0usize; steps];
    for s in (0..steps).rev() {
        chosen[s] = cur;
        if let Some(p) = dp_prev[s][cur] {
            cur = p;
        }
    }
    for (s, &i) in chosen.iter().enumerate() {
        voicings.push(layers[s][i].clone());
    }
    let mut transitions = Vec::with_capacity(steps.saturating_sub(1));
    let (mut total_dist, mut total_cost) = (0u32, 0u32);
    for pair in voicings.windows(2) {
        let tr = analyze_voice_leading(&pair[0].notes, &pair[1].notes, cfg)?;
        total_dist += tr.total_semitone_distance;
        total_cost += tr.weighted_cost;
        transitions.push(tr);
    }
    Ok(OptimizedProgression {
        voicings,
        transitions,
        total_weighted_cost: total_cost,
        total_semitone_distance: total_dist,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceRole {
    Bass,
    InnerHarmony,
    TopMelody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumDirection {
    None,
    Down,
    Up,
    Alternating,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrumCurve {
    Linear,
    Accelerating,
    Decelerating,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityLayerConfig {
    pub base_velocity: u8,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub bass_delta: i8,
    pub inner_delta: i8,
    pub top_melody_delta: i8,
    pub deterministic_variation_depth: u8,
}

impl Default for VelocityLayerConfig {
    fn default() -> Self {
        Self {
            base_velocity: 84,
            min_velocity: 36,
            max_velocity: 118,
            bass_delta: 8,
            inner_delta: -10,
            top_melody_delta: 12,
            deterministic_variation_depth: 3,
        }
    }
}

impl VelocityLayerConfig {
    pub fn validate(&self) -> Result<(), VoicingSpecError> {
        if self.min_velocity < 1
            || self.max_velocity > MAX_MIDI
            || self.min_velocity > self.max_velocity
        {
            Err(VoicingSpecError::InvalidVelocityRange(
                self.min_velocity,
                self.max_velocity,
            ))
        } else {
            Ok(())
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumConfig {
    pub direction: StrumDirection,
    pub curve: StrumCurve,
    pub total_spread_ticks: u32,
    pub ppq: u16,
    pub bpm: f64,
}

impl Default for StrumConfig {
    fn default() -> Self {
        Self {
            direction: StrumDirection::Down,
            curve: StrumCurve::Decelerating,
            total_spread_ticks: 24,
            ppq: 480,
            bpm: 120.0,
        }
    }
}

impl StrumConfig {
    pub fn validate(&self) -> Result<(), VoicingSpecError> {
        if self.ppq == 0 || !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(VoicingSpecError::InvalidStrumConfig(
                "BPM 与 PPQ 必须大于 0".to_string(),
            ));
        }
        if self.total_spread_ticks > u32::from(self.ppq) * 2 {
            return Err(VoicingSpecError::InvalidStrumConfig(format!(
                "扫弦跨度 {} tick 超出两拍",
                self.total_spread_ticks
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct VoicedNoteEvent {
    pub voice_index: usize,
    pub midi_note: u8,
    pub role: VoiceRole,
    pub velocity: u8,
    pub tick_offset: u32,
    pub ms_offset: f64,
}

pub fn apply_velocity_and_strum(
    voicing: &GeneratedVoicing,
    step: usize,
    vc: &VelocityLayerConfig,
    sc: &StrumConfig,
) -> Result<Vec<VoicedNoteEvent>, VoicingSpecError> {
    use StrumDirection as SD;
    use VoiceRole as VR;
    if voicing.notes.is_empty() {
        return Err(VoicingSpecError::EmptyInput("声部音符"));
    }
    vc.validate()?;
    sc.validate()?;
    let n = voicing.notes.len();
    let dir = match sc.direction {
        SD::Alternating if step % 2 == 0 => SD::Down,
        SD::Alternating => SD::Up,
        other => other,
    };
    let ms_per_tick = 60_000.0 / (sc.bpm * f64::from(sc.ppq));
    let denom = n.saturating_sub(1).max(1) as f64;
    let mut events = Vec::with_capacity(n);
    for (i, &note) in voicing.notes.iter().enumerate() {
        let (role, rd) = if i == 0 {
            (VR::Bass, vc.bass_delta)
        } else if i + 1 == n {
            (VR::TopMelody, vc.top_melody_delta)
        } else {
            (VR::InnerHarmony, vc.inner_delta)
        };
        let h = ((step as u32).wrapping_mul(31).wrapping_add(i as u32 * 17) + u32::from(note)) % 5;
        let det = if vc.deterministic_variation_depth == 0 {
            0
        } else {
            ((h as i16 - 2) * i16::from(vc.deterministic_variation_depth)) / 2
        };
        let velocity = (i16::from(vc.base_velocity) + i16::from(rd) + det)
            .clamp(i16::from(vc.min_velocity), i16::from(vc.max_velocity))
            as u8;
        let tick_offset = if dir == SD::None || n <= 1 {
            0
        } else {
            let pos = if dir == SD::Up { n - 1 - i } else { i };
            let c = (pos as f64 / denom).clamp(0.0, 1.0);
            let w = match sc.curve {
                StrumCurve::Linear => c,
                StrumCurve::Accelerating => c * c,
                StrumCurve::Decelerating => 1.0 - (1.0 - c) * (1.0 - c),
            };
            (w * f64::from(sc.total_spread_ticks)).round() as u32
        };
        events.push(VoicedNoteEvent {
            voice_index: i,
            midi_note: note,
            role,
            velocity,
            tick_offset,
            ms_offset: f64::from(tick_offset) * ms_per_tick,
        });
    }
    Ok(events)
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordStepReport {
    pub step_index: usize,
    pub recognized_symbol: String,
    pub notes: Vec<u8>,
    pub events: Vec<VoicedNoteEvent>,
    pub transition_from_prev: Option<VoiceLeadingTransition>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HarmonicAnalysisReport {
    pub steps: Vec<ChordStepReport>,
    pub total_semitone_distance: u32,
    pub average_transition_distance: f64,
    pub common_tone_retention_ratio: f64,
    pub lowest_midi_used: u8,
    pub highest_midi_used: u8,
    pub violation_counts: BTreeMap<VoiceLeadingViolationKind, usize>,
    pub overall_smoothness_score: u16,
    pub chinese_summary: String,
    pub chinese_recommendations: Vec<String>,
}

pub fn build_harmonic_analysis_report(
    prog: &OptimizedProgression,
    vc: &VelocityLayerConfig,
    sc: &StrumConfig,
) -> Result<HarmonicAnalysisReport, VoicingSpecError> {
    use VoiceLeadingViolationKind as VK;
    if prog.voicings.is_empty() {
        return Err(VoicingSpecError::EmptyInput("和弦进行报告"));
    }
    vc.validate()?;
    sc.validate()?;
    let mut steps = Vec::with_capacity(prog.voicings.len());
    let (mut lo_used, mut hi_used) = (MAX_MIDI, 0u8);
    let (mut ret_sum, mut aligned_sum, mut score_sum) = (0usize, 0usize, 0u32);
    let mut v_counts: BTreeMap<VK, usize> = BTreeMap::new();
    for (idx, v) in prog.voicings.iter().enumerate() {
        for &n in &v.notes {
            lo_used = lo_used.min(n);
            hi_used = hi_used.max(n);
        }
        let rec = recognize_best_chord(&v.notes)?;
        let events = apply_velocity_and_strum(v, idx, vc, sc)?;
        let tr_opt = idx
            .checked_sub(1)
            .and_then(|k| prog.transitions.get(k))
            .cloned();
        if let Some(tr) = &tr_opt {
            ret_sum += tr.common_tones_retained.len();
            aligned_sum += tr.aligned_voices;
            score_sum += u32::from(tr.smoothness_score);
            for viol in &tr.violations {
                *v_counts.entry(viol.kind).or_insert(0) += 1;
            }
        }
        steps.push(ChordStepReport {
            step_index: idx,
            recognized_symbol: rec.symbol,
            notes: v.notes.clone(),
            events,
            transition_from_prev: tr_opt,
        });
    }
    let tr_cnt = prog.transitions.len();
    let (avg_dist, score) = if tr_cnt == 0 {
        (0.0, 1000)
    } else {
        (
            f64::from(prog.total_semitone_distance) / tr_cnt as f64,
            (score_sum / tr_cnt as u32) as u16,
        )
    };
    let ratio = if aligned_sum == 0 {
        1.0
    } else {
        ret_sum as f64 / aligned_sum as f64
    };
    let total_v: usize = v_counts.values().sum();
    let mut recs = Vec::new();
    if total_v == 0 {
        recs.push("声部进行整体平稳无违规，可直接用于键盘或弦乐编配。".to_string());
    }
    for kind in v_counts.keys() {
        let tip = match kind {
            VK::ParallelFifth | VK::ParallelOctave => {
                "建议切换 Drop 2 或反向低音转位以消除平行五八度。"
            }
            VK::VoiceCrossing => "建议启用共同音保持并收紧声部重叠，避免声部交叉。",
            VK::ExcessiveLeap => "部分声部跳进较大，建议放宽转位以降低总半音距离。",
            _ => "请检查音域边界与和弦跨度约束。",
        };
        if !recs.iter().any(|r| r == tip) {
            recs.push(tip.to_string());
        }
    }
    if sc.direction != StrumDirection::None && sc.total_spread_ticks > 0 {
        recs.push(format!(
            "已启用微扫弦偏移（{} tick），建议配合力度分层。",
            sc.total_spread_ticks
        ));
    }
    Ok(HarmonicAnalysisReport {
        chinese_summary: format!(
            "共分析 {} 个和弦、{} 次衔接：总距离 {}（均 {:.2} 半音），共同音率 {:.1}%，音域 {}..={}，平滑度 {}/1000，违规 {} 项。",
            steps.len(),
            tr_cnt,
            prog.total_semitone_distance,
            avg_dist,
            ratio * 100.0,
            lo_used,
            hi_used,
            score,
            total_v
        ),
        steps,
        total_semitone_distance: prog.total_semitone_distance,
        average_transition_distance: avg_dist,
        common_tone_retention_ratio: ratio,
        lowest_midi_used: lo_used,
        highest_midi_used: hi_used,
        violation_counts: v_counts,
        overall_smoothness_score: score,
        chinese_recommendations: recs,
    })
}
