#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIDI_MAX: u8 = 127;
const OCTAVE: u8 = 12;
const CHROMATIC_MASK: u16 = 0x0FFF;
const MAX_STEPS: i32 = 120;
const MAX_BEND: f64 = 48.0;

#[derive(Debug, Clone, PartialEq)]
pub enum ScaleSnapError {
    InvalidMidiParam(&'static str, u8, u8),
    InvalidBitMask(&'static str, u16, &'static str),
    InvalidRangeBounds(u8, u8),
    TransposeStepsOutOfRange(i32, i32),
    InvalidPitchBendRange(f64),
    InvalidTimeline(&'static str, u64, u64),
    EmptyScaleTargetRange(u8, u8),
    UnknownActiveVoice(u64),
}

impl fmt::Display for ScaleSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMidiParam(k, v, m) => {
                write!(f, "MIDI 参数「{k}」超出 0..={m} 合法范围：{v}")
            }
            Self::InvalidBitMask(k, m, d) => write!(f, "{k}位掩码无效（0x{m:04X}）：{d}"),
            Self::InvalidRangeBounds(lo, hi) => {
                write!(f, "音域范围无效：下限 {lo} 须 <= 上限 {hi} 且 <= 127")
            }
            Self::TransposeStepsOutOfRange(s, m) => {
                write!(f, "自然音阶移调度数 {s} 超出 -{m}..={m} 范围")
            }
            Self::InvalidPitchBendRange(s) => {
                write!(f, "弯音范围无效：{s} 半音（须为 0..=48.0 有限正数）")
            }
            Self::InvalidTimeline(msg, a, b) => write!(f, "{msg}（{a} / {b}）"),
            Self::EmptyScaleTargetRange(a, b) => {
                write!(f, "目标音域 {a}..={b} 内不存在当前音阶内音")
            }
            Self::UnknownActiveVoice(id) => write!(f, "未找到编号为 {id} 的活跃发声复音"),
        }
    }
}

impl Error for ScaleSnapError {}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

impl PitchClass {
    pub fn from_u8(v: u8) -> Result<Self, ScaleSnapError> {
        Ok(match v {
            0 => Self::C,
            1 => Self::CSharp,
            2 => Self::D,
            3 => Self::DSharp,
            4 => Self::E,
            5 => Self::F,
            6 => Self::FSharp,
            7 => Self::G,
            8 => Self::GSharp,
            9 => Self::A,
            10 => Self::ASharp,
            11 => Self::B,
            _ => return Err(ScaleSnapError::InvalidMidiParam("音级", v, 11)),
        })
    }

    pub fn from_midi(note: u8) -> Result<Self, ScaleSnapError> {
        check_midi(note)?;
        Self::from_u8(note % OCTAVE)
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn transpose_semitones(self, semitones: i32) -> Self {
        let v = (i32::from(self as u8) + semitones).rem_euclid(12) as u8;
        match Self::from_u8(v) {
            Ok(pc) => pc,
            Err(_) => Self::C,
        }
    }

    pub fn interval_up_to(self, other: Self) -> u8 {
        (other as u8 + OCTAVE - self as u8) % OCTAVE
    }

    pub fn shortest_distance_to(self, other: Self) -> u8 {
        let up = self.interval_up_to(other);
        up.min(OCTAVE - up)
    }

    pub fn name(self) -> &'static str {
        [
            "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
        ][usize::from(self as u8)]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScaleCategory {
    DiatonicMajorMinor,
    ChurchMode,
    Pentatonic,
    Blues,
    SymmetricDiminishedAugmented,
    Chromatic,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScaleKind {
    Major,
    NaturalMinor,
    HarmonicMinor,
    MelodicMinorAscending,
    Dorian,
    Phrygian,
    Lydian,
    Mixolydian,
    Locrian,
    MajorPentatonic,
    MinorPentatonic,
    MinorBlues,
    MajorBlues,
    HalfWholeDiminished,
    WholeHalfDiminished,
    WholeTone,
    Augmented,
    Chromatic,
    Custom(u16),
}

impl ScaleKind {
    fn meta(self) -> (u16, ScaleCategory, &'static str) {
        use ScaleCategory as C;
        match self {
            Self::Major => (0b1010_1011_0101, C::DiatonicMajorMinor, "自然大调"),
            Self::NaturalMinor => (0b0101_1010_1101, C::DiatonicMajorMinor, "自然小调"),
            Self::HarmonicMinor => (0b1001_1010_1101, C::DiatonicMajorMinor, "和声小调"),
            Self::MelodicMinorAscending => {
                (0b1010_1010_1101, C::DiatonicMajorMinor, "旋律小调（上行）")
            }
            Self::Dorian => (0b0110_1010_1101, C::ChurchMode, "多利亚调式"),
            Self::Phrygian => (0b0101_1010_1011, C::ChurchMode, "弗里吉亚调式"),
            Self::Lydian => (0b1010_1101_0101, C::ChurchMode, "利底亚调式"),
            Self::Mixolydian => (0b0110_1011_0101, C::ChurchMode, "混合利底亚调式"),
            Self::Locrian => (0b0101_0110_1011, C::ChurchMode, "洛克利亚调式"),
            Self::MajorPentatonic => (0b0010_1001_0101, C::Pentatonic, "大调五声音阶"),
            Self::MinorPentatonic => (0b0100_1010_1001, C::Pentatonic, "小调五声音阶"),
            Self::MinorBlues => (0b0100_1110_1001, C::Blues, "小调布鲁斯音阶"),
            Self::MajorBlues => (0b0010_1001_1101, C::Blues, "大调布鲁斯音阶"),
            Self::HalfWholeDiminished => (
                0b0110_1101_1011,
                C::SymmetricDiminishedAugmented,
                "半全减音阶",
            ),
            Self::WholeHalfDiminished => (
                0b1011_0110_1101,
                C::SymmetricDiminishedAugmented,
                "全半减音阶",
            ),
            Self::WholeTone => (
                0b0101_0101_0101,
                C::SymmetricDiminishedAugmented,
                "全音音阶",
            ),
            Self::Augmented => (0b1001_1001_1001, C::SymmetricDiminishedAugmented, "增音阶"),
            Self::Chromatic => (0b1111_1111_1111, C::Chromatic, "十二平均律半音阶"),
            Self::Custom(bits) => (bits, C::Custom, "自定义音阶"),
        }
    }

    pub fn raw_mask(self) -> u16 {
        self.meta().0
    }
    pub fn category(self) -> ScaleCategory {
        self.meta().1
    }
    pub fn zh_name(self) -> &'static str {
        self.meta().2
    }

    pub fn builtin_kinds() -> [Self; 18] {
        [
            Self::Major,
            Self::NaturalMinor,
            Self::HarmonicMinor,
            Self::MelodicMinorAscending,
            Self::Dorian,
            Self::Phrygian,
            Self::Lydian,
            Self::Mixolydian,
            Self::Locrian,
            Self::MajorPentatonic,
            Self::MinorPentatonic,
            Self::MinorBlues,
            Self::MajorBlues,
            Self::HalfWholeDiminished,
            Self::WholeHalfDiminished,
            Self::WholeTone,
            Self::Augmented,
            Self::Chromatic,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ScaleMask {
    bits: u16,
}

impl ScaleMask {
    pub fn new(bits: u16) -> Result<Self, ScaleSnapError> {
        if bits & !CHROMATIC_MASK != 0 {
            return Err(mask_err("音阶", bits, "仅允许使用低 12 位表示 12-TET 音级"));
        }
        if (bits & 1) == 0 {
            return Err(mask_err("音阶", bits, "不能为空且必须包含主音位 0"));
        }
        Ok(Self { bits })
    }

    pub fn from_intervals(intervals: &[u8]) -> Result<Self, ScaleSnapError> {
        let mut bits = 0u16;
        for &iv in intervals {
            check_param("音程", iv, 11)?;
            bits |= 1u16 << iv;
        }
        Self::new(bits)
    }

    pub fn contains_interval(self, semitone: u8) -> bool {
        (self.bits & (1u16 << (semitone % OCTAVE))) != 0
    }

    pub fn intervals(self) -> Vec<u8> {
        (0..OCTAVE).filter(|&s| self.contains_interval(s)).collect()
    }

    pub fn rotate_to_absolute(self, root: PitchClass) -> u16 {
        rot_left(self.bits, root.as_u8())
    }

    pub fn from_absolute_and_root(abs_mask: u16, root: PitchClass) -> Result<Self, ScaleSnapError> {
        if abs_mask & !CHROMATIC_MASK != 0 {
            return Err(mask_err("绝对音级", abs_mask, "超出低 12 位范围"));
        }
        Self::new(rot_left(abs_mask, (12 - root.as_u8()) % 12))
    }

    pub fn is_symmetric(self) -> bool {
        (1..OCTAVE).any(|s| rot_left(self.bits, s) == self.bits)
    }
}

fn rot_left(bits: u16, shift: u8) -> u16 {
    let s = shift % OCTAVE;
    if s == 0 {
        bits & CHROMATIC_MASK
    } else {
        ((bits << s) | (bits >> (OCTAVE - s))) & CHROMATIC_MASK
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaleSpec {
    pub root: PitchClass,
    pub kind: ScaleKind,
    pub mask: ScaleMask,
    intervals: Vec<u8>,
}

impl ScaleSpec {
    pub fn new(root: PitchClass, kind: ScaleKind) -> Result<Self, ScaleSnapError> {
        let mask = ScaleMask::new(kind.raw_mask())?;
        Ok(Self {
            root,
            kind,
            intervals: mask.intervals(),
            mask,
        })
    }

    pub fn absolute_mask(&self) -> u16 {
        self.mask.rotate_to_absolute(self.root)
    }
    pub fn intervals(&self) -> &[u8] {
        &self.intervals
    }
    pub fn degree_count(&self) -> usize {
        self.intervals.len()
    }
    pub fn contains_pitch_class(&self, pc: PitchClass) -> bool {
        self.mask.contains_interval(self.root.interval_up_to(pc))
    }
    pub fn contains_midi_note(&self, note: u8) -> Result<bool, ScaleSnapError> {
        Ok(self.contains_pitch_class(PitchClass::from_midi(note)?))
    }

    pub fn all_midi_notes_in_range(&self, lo: u8, hi: u8) -> Result<Vec<u8>, ScaleSnapError> {
        check_range(lo, hi)?;
        Ok((lo..=hi)
            .filter(|&n| PitchClass::from_u8(n % 12).is_ok_and(|pc| self.contains_pitch_class(pc)))
            .collect())
    }

    fn nearest_in_bounds(
        &self,
        raw: i32,
        lo: u8,
        hi: u8,
        tie_break: TieBreakPolicy,
    ) -> Result<Option<u8>, ScaleSnapError> {
        let cands = self.all_midi_notes_in_range(lo, hi)?;
        let Some(&first) = cands.first() else {
            return Ok(None);
        };
        let (mut best, mut dist, mut tie) = (first, (i32::from(first) - raw).abs(), None);
        for &c in &cands[1..] {
            let d = (i32::from(c) - raw).abs();
            if d < dist {
                (best, dist, tie) = (c, d, None);
            } else if d == dist {
                tie = Some((best, c));
            }
        }
        Ok(tie.map_or(Some(best), |(a, b)| resolve_tie(a, b, self.root, tie_break)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TieBreakPolicy {
    RoundUp,
    RoundDown,
    PreferRoot,
    PreferFifth,
    MuteOnTie,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutOfScalePolicy {
    SnapNearest,
    SnapUpOnly,
    SnapDownOnly,
    PreserveOriginal,
    PreserveLeadingTone,
    MuteOutOfScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffScaleTransposePolicy {
    SnapBeforeTranspose,
    PreserveChromaticOffset,
    PreserveOriginalPitch,
    MuteOffScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeFoldPolicy {
    OctaveFold,
    ClampToBounds,
    ReflectBounce,
    DropOutOfRange,
    ScaleDegreeFold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeFoldConfig {
    pub min_note: u8,
    pub max_note: u8,
    pub policy: RangeFoldPolicy,
    pub tie_break: TieBreakPolicy,
}

impl RangeFoldConfig {
    pub fn full_midi(policy: RangeFoldPolicy) -> Self {
        Self {
            min_note: 0,
            max_note: MIDI_MAX,
            policy,
            tie_break: TieBreakPolicy::RoundUp,
        }
    }

    pub fn bounded(
        min_note: u8,
        max_note: u8,
        policy: RangeFoldPolicy,
        tie_break: TieBreakPolicy,
    ) -> Result<Self, ScaleSnapError> {
        check_range(min_note, max_note)?;
        Ok(Self {
            min_note,
            max_note,
            policy,
            tie_break,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeFoldResult {
    pub folded_note: Option<u8>,
    pub was_out_of_range: bool,
    pub octave_shifts: i32,
}

pub fn fold_midi_pitch(
    raw_pitch: i32,
    scale: Option<&ScaleSpec>,
    cfg: &RangeFoldConfig,
) -> Result<RangeFoldResult, ScaleSnapError> {
    check_range(cfg.min_note, cfg.max_note)?;
    let (lo, hi) = (i32::from(cfg.min_note), i32::from(cfg.max_note));
    if (lo..=hi).contains(&raw_pitch) {
        return Ok(RangeFoldResult {
            folded_note: Some(raw_pitch as u8),
            was_out_of_range: false,
            octave_shifts: 0,
        });
    }
    let s = if raw_pitch < lo {
        (lo - raw_pitch + 11) / 12
    } else {
        -((raw_pitch - hi + 11) / 12)
    };
    let p = raw_pitch + s * 12;
    let (folded_note, octave_shifts) = match cfg.policy {
        RangeFoldPolicy::DropOutOfRange => (None, 0),
        RangeFoldPolicy::ClampToBounds => (Some(raw_pitch.clamp(lo, hi) as u8), 0),
        RangeFoldPolicy::OctaveFold => (Some(p.clamp(lo, hi) as u8), s),
        RangeFoldPolicy::ReflectBounce => {
            let span = hi - lo;
            let off = if span == 0 {
                0
            } else {
                (raw_pitch - lo).rem_euclid(span * 2)
            };
            let b = if off <= span {
                lo + off
            } else {
                hi - (off - span)
            };
            (Some(b as u8), 0)
        }
        RangeFoldPolicy::ScaleDegreeFold => {
            let note = match scale {
                Some(sc) => {
                    let sn = sc.nearest_in_bounds(p, cfg.min_note, cfg.max_note, cfg.tie_break)?;
                    if sn.is_none() && cfg.tie_break != TieBreakPolicy::MuteOnTie {
                        return Err(ScaleSnapError::EmptyScaleTargetRange(
                            cfg.min_note,
                            cfg.max_note,
                        ));
                    }
                    sn
                }
                None => Some(p.clamp(lo, hi) as u8),
            };
            (note, s)
        }
    };
    Ok(RangeFoldResult {
        folded_note,
        was_out_of_range: true,
        octave_shifts,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordQuality {
    MajorTriad,
    MinorTriad,
    DiminishedTriad,
    AugmentedTriad,
    Sus2,
    Sus4,
    Dominant7,
    Major7,
    Minor7,
    Power5,
    Custom(u16),
}

impl ChordQuality {
    pub fn raw_mask(self) -> Result<u16, ScaleSnapError> {
        Ok(match self {
            Self::MajorTriad => 0b0000_1001_0001,
            Self::MinorTriad => 0b0000_1000_1001,
            Self::DiminishedTriad => 0b0000_0100_1001,
            Self::AugmentedTriad => 0b0001_0001_0001,
            Self::Sus2 => 0b0000_1000_0101,
            Self::Sus4 => 0b0000_1010_0001,
            Self::Dominant7 => 0b0100_1001_0001,
            Self::Major7 => 0b1000_1001_0001,
            Self::Minor7 => 0b0100_1000_1001,
            Self::Power5 => 0b0000_1000_0001,
            Self::Custom(bits) if bits & !CHROMATIC_MASK == 0 && (bits & 1) != 0 => bits,
            Self::Custom(bits) => return Err(mask_err("和弦", bits, "仅限低 12 位且包含根音位 0")),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordEvent {
    pub start_tick: u64,
    pub end_tick: u64,
    pub root: PitchClass,
    pub bass_override: Option<PitchClass>,
    pub quality: ChordQuality,
}

impl ChordEvent {
    pub fn new(
        start_tick: u64,
        end_tick: u64,
        root: PitchClass,
        bass_override: Option<PitchClass>,
        quality: ChordQuality,
    ) -> Result<Self, ScaleSnapError> {
        if start_tick >= end_tick {
            return Err(tl_err("和弦时间区间无效", start_tick, end_tick));
        }
        let _ = quality.raw_mask()?;
        Ok(Self {
            start_tick,
            end_tick,
            root,
            bass_override,
            quality,
        })
    }

    pub fn effective_bass(&self) -> PitchClass {
        self.bass_override.map_or(self.root, |b| b)
    }

    pub fn chord_pitch_classes(&self) -> Result<BTreeSet<PitchClass>, ScaleSnapError> {
        let mask = self.quality.raw_mask()?;
        let mut set: BTreeSet<PitchClass> = (0..OCTAVE)
            .filter(|&s| (mask & (1u16 << s)) != 0)
            .map(|s| self.root.transpose_semitones(i32::from(s)))
            .collect();
        set.insert(self.effective_bass());
        Ok(set)
    }

    pub fn locked_pitch_classes(
        &self,
        policy: ChordRootLockPolicy,
    ) -> Result<BTreeSet<PitchClass>, ScaleSnapError> {
        use ChordRootLockPolicy as P;
        match policy {
            P::Disabled => Ok(BTreeSet::new()),
            P::LockRootOnly => Ok([self.root, self.effective_bass()].into_iter().collect()),
            P::LockRootAndFifth => {
                let mut set: BTreeSet<_> = [self.root, self.effective_bass()].into_iter().collect();
                let m = self.quality.raw_mask()?;
                if let Some(iv) = [7u8, 6, 8].into_iter().find(|&iv| (m & (1u16 << iv)) != 0) {
                    set.insert(self.root.transpose_semitones(i32::from(iv)));
                }
                Ok(set)
            }
            P::LockChordTones | P::SnapToNearestChordTone => self.chord_pitch_classes(),
        }
    }

    pub fn nearest_chord_tone(
        &self,
        midi_note: u8,
        tie_break: TieBreakPolicy,
    ) -> Result<Option<u8>, ScaleSnapError> {
        check_midi(midi_note)?;
        let pcs = self.chord_pitch_classes()?;
        if pcs.contains(&PitchClass::from_midi(midi_note)?) {
            return Ok(Some(midi_note));
        }
        let (down, up) = find_down_up(midi_note, |pc| pcs.contains(&pc));
        Ok(pick_nearest(down, up, self.root, tie_break).0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordRootLockPolicy {
    Disabled,
    LockRootOnly,
    LockRootAndFifth,
    LockChordTones,
    SnapToNearestChordTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordLockConfig {
    pub policy: ChordRootLockPolicy,
    pub max_locked_midi: Option<u8>,
}

impl ChordLockConfig {
    pub fn disabled() -> Self {
        Self {
            policy: ChordRootLockPolicy::Disabled,
            max_locked_midi: None,
        }
    }
    pub fn new(
        policy: ChordRootLockPolicy,
        max_locked_midi: Option<u8>,
    ) -> Result<Self, ScaleSnapError> {
        if let Some(limit) = max_locked_midi {
            check_midi(limit)?;
        }
        Ok(Self {
            policy,
            max_locked_midi,
        })
    }
    pub fn applies_to_note(&self, note: u8) -> bool {
        self.policy != ChordRootLockPolicy::Disabled
            && self.max_locked_midi.is_none_or(|limit| note <= limit)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordTrack {
    events: Vec<ChordEvent>,
}

impl ChordTrack {
    pub fn new(events: Vec<ChordEvent>) -> Result<Self, ScaleSnapError> {
        let mut prev_end = None;
        for ev in &events {
            if ev.start_tick >= ev.end_tick {
                return Err(tl_err("和弦时间区间无效", ev.start_tick, ev.end_tick));
            }
            let _ = ev.quality.raw_mask()?;
            if let Some(end) = prev_end
                && ev.start_tick < end
            {
                return Err(tl_err("和弦轨存在重叠区间", end, ev.start_tick));
            }
            prev_end = Some(ev.end_tick);
        }
        Ok(Self { events })
    }

    pub fn chord_at(&self, tick: u64) -> Option<&ChordEvent> {
        let idx = self.events.partition_point(|ev| ev.start_tick <= tick);
        let cand = self.events.get(idx.checked_sub(1)?)?;
        (tick >= cand.start_tick && tick < cand.end_tick).then_some(cand)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapConfig {
    pub out_of_scale: OutOfScalePolicy,
    pub tie_break: TieBreakPolicy,
    pub chord_lock: ChordLockConfig,
    pub range_fold: RangeFoldConfig,
}

impl SnapConfig {
    pub fn default_snap() -> Self {
        Self {
            out_of_scale: OutOfScalePolicy::SnapNearest,
            tie_break: TieBreakPolicy::RoundUp,
            chord_lock: ChordLockConfig::disabled(),
            range_fold: RangeFoldConfig::full_midi(RangeFoldPolicy::OctaveFold),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapOutcome {
    AlreadyInScale,
    SnappedToScale,
    PreservedOutOfScale,
    PreservedLeadingTone,
    MutedOutOfScale,
    MutedOnTie,
    ChordRootLocked,
    SnappedToChordTone,
    DroppedByRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapDecision {
    pub original_note: u8,
    pub target_note: Option<u8>,
    pub semitone_delta: i32,
    pub tie_occurred: bool,
    pub octave_fold_shifts: i32,
    pub outcome: SnapOutcome,
}

pub fn snap_midi_note(
    note: u8,
    scale: &ScaleSpec,
    chord: Option<&ChordEvent>,
    cfg: &SnapConfig,
) -> Result<SnapDecision, ScaleSnapError> {
    use OutOfScalePolicy as OP;
    use SnapOutcome as SO;
    check_midi(note)?;
    check_range(cfg.range_fold.min_note, cfg.range_fold.max_note)?;
    if let Some(lim) = cfg.chord_lock.max_locked_midi {
        check_midi(lim)?;
    }

    let cl = cfg.chord_lock;
    let (resolved, tie, out) = if let Some(ch) = chord
        && cl.applies_to_note(note)
        && cl.policy == ChordRootLockPolicy::SnapToNearestChordTone
    {
        (
            ch.nearest_chord_tone(note, cfg.tie_break)?,
            false,
            SO::SnappedToChordTone,
        )
    } else if let Some(ch) = chord
        && cl.applies_to_note(note)
        && ch
            .locked_pitch_classes(cl.policy)?
            .contains(&PitchClass::from_midi(note)?)
    {
        (Some(note), false, SO::ChordRootLocked)
    } else if scale.contains_midi_note(note)? {
        (Some(note), false, SO::AlreadyInScale)
    } else {
        let (dn, up) = find_down_up(note, |pc| scale.contains_pitch_class(pc));
        match cfg.out_of_scale {
            OP::PreserveOriginal => (Some(note), false, SO::PreservedOutOfScale),
            OP::MuteOutOfScale => (None, false, SO::MutedOutOfScale),
            OP::PreserveLeadingTone
                if PitchClass::from_midi(note)? == scale.root.transpose_semitones(-1) =>
            {
                (Some(note), false, SO::PreservedLeadingTone)
            }
            OP::SnapUpOnly => (up.or(dn).map(|(n, _)| n), false, SO::SnappedToScale),
            OP::SnapDownOnly => (dn.or(up).map(|(n, _)| n), false, SO::SnappedToScale),
            OP::SnapNearest | OP::PreserveLeadingTone => {
                let (res, is_tie) = pick_nearest(dn, up, scale.root, cfg.tie_break);
                let so = match (res, is_tie) {
                    (Some(_), _) => SO::SnappedToScale,
                    (None, true) => SO::MutedOnTie,
                    (None, false) => SO::MutedOutOfScale,
                };
                (res, is_tie, so)
            }
        }
    };

    let (target_note, octave_fold_shifts, outcome) = match resolved {
        None => (None, 0, out),
        Some(raw) => {
            let f = fold_midi_pitch(i32::from(raw), Some(scale), &cfg.range_fold)?;
            (
                f.folded_note,
                f.octave_shifts,
                f.folded_note.map_or(SO::DroppedByRange, |_| out),
            )
        }
    };
    Ok(SnapDecision {
        original_note: note,
        target_note,
        semitone_delta: target_note.map_or(0, |n| i32::from(n) - i32::from(note)),
        tie_occurred: tie,
        octave_fold_shifts,
        outcome,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiatonicTransposeConfig {
    pub degree_steps: i32,
    pub off_scale_policy: OffScaleTransposePolicy,
    pub tie_break: TieBreakPolicy,
    pub chord_lock: ChordLockConfig,
    pub range_fold: RangeFoldConfig,
}

impl DiatonicTransposeConfig {
    pub fn new(degree_steps: i32) -> Result<Self, ScaleSnapError> {
        check_steps(degree_steps)?;
        Ok(Self {
            degree_steps,
            off_scale_policy: OffScaleTransposePolicy::SnapBeforeTranspose,
            tie_break: TieBreakPolicy::RoundUp,
            chord_lock: ChordLockConfig::disabled(),
            range_fold: RangeFoldConfig::full_midi(RangeFoldPolicy::OctaveFold),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransposeOutcome {
    TransposedDiatonically,
    TransposedWithChromaticOffset,
    PreservedOriginalOffScale,
    ChordRootLocked,
    MutedOffScale,
    MutedOnTie,
    DroppedByRange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransposeDecision {
    pub original_note: u8,
    pub target_note: Option<u8>,
    pub semitone_delta: i32,
    pub chromatic_offset_preserved: i32,
    pub octave_fold_shifts: i32,
    pub outcome: TransposeOutcome,
}

pub fn diatonic_transpose_note(
    note: u8,
    scale: &ScaleSpec,
    chord: Option<&ChordEvent>,
    cfg: &DiatonicTransposeConfig,
) -> Result<TransposeDecision, ScaleSnapError> {
    use OffScaleTransposePolicy as OS;
    use TransposeOutcome as TO;
    check_midi(note)?;
    check_steps(cfg.degree_steps)?;
    check_range(cfg.range_fold.min_note, cfg.range_fold.max_note)?;
    if let Some(lim) = cfg.chord_lock.max_locked_midi {
        check_midi(lim)?;
    }

    let done = |raw, off, sc, out| finish_transpose(note, raw, off, sc, &cfg.range_fold, out);
    if let Some(ch) = chord
        && cfg.chord_lock.applies_to_note(note)
        && ch
            .locked_pitch_classes(cfg.chord_lock.policy)?
            .contains(&PitchClass::from_midi(note)?)
    {
        return done(Some(i32::from(note)), 0, Some(scale), TO::ChordRootLocked);
    }

    let (anchor, off) = if scale.contains_midi_note(note)? {
        (note, 0i32)
    } else {
        match cfg.off_scale_policy {
            OS::MuteOffScale => return done(None, 0, None, TO::MutedOffScale),
            OS::PreserveOriginalPitch => {
                return done(
                    Some(i32::from(note)),
                    0,
                    Some(scale),
                    TO::PreservedOriginalOffScale,
                );
            }
            OS::SnapBeforeTranspose => match snap_anchor(note, scale, cfg.tie_break)? {
                Some(snapped) => (snapped, 0i32),
                None => return done(None, 0, None, TO::MutedOnTie),
            },
            OS::PreserveChromaticOffset => {
                let (dn, up) = find_down_up(note, |pc| scale.contains_pitch_class(pc));
                let Some((a, _)) = dn.or(up) else {
                    return done(None, 0, None, TO::MutedOffScale);
                };
                (a, i32::from(note) - i32::from(a))
            }
        }
    };

    let (oct, deg) = decompose_in_scale(anchor, scale)?;
    let n = scale.degree_count() as i32;
    let total = oct * n + (deg as i32) + cfg.degree_steps;
    let raw = total.div_euclid(n) * 12
        + i32::from(scale.root.as_u8())
        + i32::from(scale.intervals()[total.rem_euclid(n) as usize])
        + off;
    let out = if off != 0 {
        TO::TransposedWithChromaticOffset
    } else {
        TO::TransposedDiatonically
    };
    done(Some(raw), off, (off == 0).then_some(scale), out)
}

pub fn remap_note_between_scales(
    note: u8,
    src: &ScaleSpec,
    dst: &ScaleSpec,
    tie_break: TieBreakPolicy,
    range_fold: &RangeFoldConfig,
) -> Result<TransposeDecision, ScaleSnapError> {
    check_midi(note)?;
    check_range(range_fold.min_note, range_fold.max_note)?;
    let Some(anchor) = snap_anchor(note, src, tie_break)? else {
        return finish_transpose(
            note,
            None,
            0,
            None,
            range_fold,
            TransposeOutcome::MutedOnTie,
        );
    };
    let (oct, deg) = decompose_in_scale(anchor, src)?;
    let mapped = (deg * dst.degree_count()) / src.degree_count();
    let raw = oct * 12 + i32::from(dst.root.as_u8()) + i32::from(dst.intervals()[mapped]);
    finish_transpose(
        note,
        Some(raw),
        0,
        Some(dst),
        range_fold,
        TransposeOutcome::TransposedDiatonically,
    )
}

fn snap_anchor(
    note: u8,
    scale: &ScaleSpec,
    tie_break: TieBreakPolicy,
) -> Result<Option<u8>, ScaleSnapError> {
    let mut sc = SnapConfig::default_snap();
    sc.tie_break = tie_break;
    sc.range_fold = RangeFoldConfig::full_midi(RangeFoldPolicy::ClampToBounds);
    Ok(snap_midi_note(note, scale, None, &sc)?.target_note)
}

fn finish_transpose(
    original_note: u8,
    raw_pitch: Option<i32>,
    chromatic_offset_preserved: i32,
    scale: Option<&ScaleSpec>,
    range_fold: &RangeFoldConfig,
    base_outcome: TransposeOutcome,
) -> Result<TransposeDecision, ScaleSnapError> {
    let (target_note, octave_fold_shifts, outcome) = match raw_pitch {
        None => (None, 0, base_outcome),
        Some(pitch) => {
            let f = fold_midi_pitch(pitch, scale, range_fold)?;
            (
                f.folded_note,
                f.octave_shifts,
                f.folded_note
                    .map_or(TransposeOutcome::DroppedByRange, |_| base_outcome),
            )
        }
    };
    Ok(TransposeDecision {
        original_note,
        target_note,
        semitone_delta: target_note.map_or(0, |n| i32::from(n) - i32::from(original_note)),
        chromatic_offset_preserved,
        octave_fold_shifts,
        outcome,
    })
}

fn decompose_in_scale(note: u8, scale: &ScaleSpec) -> Result<(i32, usize), ScaleSnapError> {
    let rel = i32::from(note) - i32::from(scale.root.as_u8());
    let iv = rel.rem_euclid(12) as u8;
    let deg = scale
        .intervals()
        .iter()
        .position(|&v| v == iv)
        .ok_or(ScaleSnapError::InvalidMidiParam("音高", note, MIDI_MAX))?;
    Ok((rel.div_euclid(12), deg))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyTrackSegment {
    pub start_tick: u64,
    pub scale: ScaleSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyTrack {
    segments: Vec<KeyTrackSegment>,
}

impl KeyTrack {
    pub fn new(segments: Vec<KeyTrackSegment>) -> Result<Self, ScaleSnapError> {
        if segments.is_empty() {
            return Err(tl_err("调性轨不能为空", 0, 0));
        }
        for pair in segments.windows(2) {
            if pair[1].start_tick <= pair[0].start_tick {
                return Err(tl_err(
                    "调性轨起始刻度须严格递增",
                    pair[0].start_tick,
                    pair[1].start_tick,
                ));
            }
        }
        Ok(Self { segments })
    }

    pub fn scale_at(&self, tick: u64) -> &ScaleSpec {
        let idx = self.segments.partition_point(|seg| seg.start_tick <= tick);
        &self.segments[idx.saturating_sub(1)].scale
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealtimeSwitchPolicy {
    HoldSustainedNotes,
    RetuneViaPitchBend,
    GracefulRetrigger,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceCollisionPolicy {
    DeduplicateKeepExisting,
    StealOldestVoice,
    ShiftToAdjacentScaleDegree,
    AllowOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RealtimeEngineConfig {
    pub snap: SnapConfig,
    pub transpose_degrees: i32,
    pub off_scale_transpose: OffScaleTransposePolicy,
    pub switch_policy: RealtimeSwitchPolicy,
    pub collision_policy: VoiceCollisionPolicy,
    pub pitch_bend_range_semitones: f64,
}

impl RealtimeEngineConfig {
    pub fn default_realtime() -> Self {
        Self {
            snap: SnapConfig::default_snap(),
            transpose_degrees: 0,
            off_scale_transpose: OffScaleTransposePolicy::SnapBeforeTranspose,
            switch_policy: RealtimeSwitchPolicy::HoldSustainedNotes,
            collision_policy: VoiceCollisionPolicy::DeduplicateKeepExisting,
            pitch_bend_range_semitones: 2.0,
        }
    }

    pub fn validate(&self) -> Result<(), ScaleSnapError> {
        let rf = self.snap.range_fold;
        check_range(rf.min_note, rf.max_note)?;
        check_steps(self.transpose_degrees)?;
        if let Some(lim) = self.snap.chord_lock.max_locked_midi {
            check_midi(lim)?;
        }
        let pb = self.pitch_bend_range_semitones;
        if !pb.is_finite() || pb <= 0.0 || pb > MAX_BEND {
            return Err(ScaleSnapError::InvalidPitchBendRange(pb));
        }
        Ok(())
    }

    fn eval(
        &self,
        note: u8,
        scale: &ScaleSpec,
        chord: Option<&ChordEvent>,
    ) -> Result<Option<u8>, ScaleSnapError> {
        if self.transpose_degrees == 0 {
            return Ok(snap_midi_note(note, scale, chord, &self.snap)?.target_note);
        }
        let cfg = DiatonicTransposeConfig {
            degree_steps: self.transpose_degrees,
            off_scale_policy: self.off_scale_transpose,
            tie_break: self.snap.tie_break,
            chord_lock: self.snap.chord_lock,
            range_fold: self.snap.range_fold,
        };
        Ok(diatonic_transpose_note(note, scale, chord, &cfg)?.target_note)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiEventInput {
    NoteOn(u64, u64, u8, u8, u8),
    NoteOff(u64, u64),
    KeyChange(u64, ScaleSpec),
    AllNotesOff(u64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProcessedMidiEvent {
    NoteOn(u64, u64, u8, u8, u8),
    NoteOff(u64, u64, u8, u8),
    PitchBendRetune(u64, u64, u8, u8, f64),
    SustainedNoteHeld(u64, u64, u8, u8),
    SuppressedDuplicate(u64, u64, u8),
    MutedEvent(u64, u64, u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ActiveVoice(u64, u8, u8, u8, u8, u64, bool);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AntiRetriggerStats {
    pub key_switches: usize,
    pub sustained_notes_held: usize,
    pub pitch_bend_retunes: usize,
    pub graceful_retriggers: usize,
    pub duplicates_suppressed: usize,
    pub voices_stolen: usize,
    pub collision_degree_shifts: usize,
}

#[derive(Debug, Clone)]
pub struct RealtimeScaleSnapEngine {
    active_scale: ScaleSpec,
    active_chord: Option<ChordEvent>,
    config: RealtimeEngineConfig,
    voices: BTreeMap<u64, ActiveVoice>,
    occupancy: BTreeMap<(u8, u8), BTreeSet<u64>>,
    stats: AntiRetriggerStats,
}

impl RealtimeScaleSnapEngine {
    pub fn new(
        initial_scale: ScaleSpec,
        initial_chord: Option<ChordEvent>,
        config: RealtimeEngineConfig,
    ) -> Result<Self, ScaleSnapError> {
        config.validate()?;
        Ok(Self {
            active_scale: initial_scale,
            active_chord: initial_chord,
            config,
            voices: BTreeMap::new(),
            occupancy: BTreeMap::new(),
            stats: AntiRetriggerStats::default(),
        })
    }

    pub fn stats(&self) -> AntiRetriggerStats {
        self.stats
    }

    pub fn process_event(
        &mut self,
        event: MidiEventInput,
    ) -> Result<Vec<ProcessedMidiEvent>, ScaleSnapError> {
        match event {
            MidiEventInput::NoteOn(id, tick, ch, note, vel) => {
                self.on_note_on(id, tick, ch, note, vel)
            }
            MidiEventInput::NoteOff(id, tick) => {
                let Some(v) = self.voices.remove(&id) else {
                    return Err(ScaleSnapError::UnknownActiveVoice(id));
                };
                if v.6 {
                    return Ok(Vec::new());
                }
                self.release_occ(v.1, v.3, id);
                Ok(vec![ProcessedMidiEvent::NoteOff(v.0, tick, v.1, v.3)])
            }
            MidiEventInput::KeyChange(tick, scale) => {
                self.active_scale = scale;
                self.stats.key_switches += 1;
                self.reconcile_sustained(tick)
            }
            MidiEventInput::AllNotesOff(tick) => {
                let active: Vec<ActiveVoice> = self.voices.values().copied().collect();
                self.voices.clear();
                self.occupancy.clear();
                Ok(active
                    .into_iter()
                    .filter(|v| !v.6)
                    .map(|v| ProcessedMidiEvent::NoteOff(v.0, tick, v.1, v.3))
                    .collect())
            }
        }
    }

    pub fn sync_tracks(
        &mut self,
        tick: u64,
        key_track: &KeyTrack,
        chord_track: &ChordTrack,
    ) -> Result<Vec<ProcessedMidiEvent>, ScaleSnapError> {
        let next_scale = key_track.scale_at(tick).clone();
        let next_chord = chord_track.chord_at(tick).cloned();
        let changed = next_scale != self.active_scale || next_chord != self.active_chord;
        if next_scale != self.active_scale {
            self.stats.key_switches += 1;
        }
        self.active_scale = next_scale;
        self.active_chord = next_chord;
        if changed {
            self.reconcile_sustained(tick)
        } else {
            Ok(Vec::new())
        }
    }

    fn on_note_on(
        &mut self,
        id: u64,
        tick: u64,
        ch: u8,
        note: u8,
        vel: u8,
    ) -> Result<Vec<ProcessedMidiEvent>, ScaleSnapError> {
        use ProcessedMidiEvent as E;
        check_param("通道", ch, 15)?;
        check_midi(note)?;
        check_param("力度", vel, MIDI_MAX)?;

        let Some(cand) = self
            .config
            .eval(note, &self.active_scale, self.active_chord.as_ref())?
        else {
            self.voices
                .insert(id, ActiveVoice(id, ch, note, note, vel, tick, true));
            return Ok(vec![E::MutedEvent(id, tick, note)]);
        };

        let mut out = Vec::new();
        let rendered = if !self.is_busy(ch, cand) {
            cand
        } else {
            match self.config.collision_policy {
                VoiceCollisionPolicy::DeduplicateKeepExisting => {
                    self.stats.duplicates_suppressed += 1;
                    self.voices
                        .insert(id, ActiveVoice(id, ch, note, cand, vel, tick, true));
                    return Ok(vec![E::SuppressedDuplicate(id, tick, cand)]);
                }
                VoiceCollisionPolicy::StealOldestVoice => {
                    let old = self.occupancy.get(&(ch, cand)).and_then(|ids| {
                        ids.iter()
                            .filter_map(|&vid| self.voices.get(&vid).map(|v| (v.5, vid)))
                            .min()
                    });
                    if let Some((_, old_id)) = old {
                        self.release_occ(ch, cand, old_id);
                        if let Some(v) = self.voices.get_mut(&old_id) {
                            v.6 = true;
                        }
                        self.stats.voices_stolen += 1;
                        out.push(E::NoteOff(old_id, tick, ch, cand));
                    }
                    cand
                }
                VoiceCollisionPolicy::ShiftToAdjacentScaleDegree => {
                    let rf = self.config.snap.range_fold;
                    let alt = self
                        .active_scale
                        .all_midi_notes_in_range(rf.min_note, rf.max_note)?
                        .into_iter()
                        .filter(|&n| n != cand && !self.is_busy(ch, n))
                        .min_by_key(|&n| (n.abs_diff(cand), n));
                    let Some(shifted) = alt else {
                        self.stats.duplicates_suppressed += 1;
                        return Ok(vec![E::SuppressedDuplicate(id, tick, cand)]);
                    };
                    self.stats.collision_degree_shifts += 1;
                    shifted
                }
                VoiceCollisionPolicy::AllowOverlap => cand,
            }
        };

        self.occupancy.entry((ch, rendered)).or_default().insert(id);
        self.voices
            .insert(id, ActiveVoice(id, ch, note, rendered, vel, tick, false));
        out.push(E::NoteOn(id, tick, ch, rendered, vel));
        Ok(out)
    }

    fn reconcile_sustained(
        &mut self,
        tick: u64,
    ) -> Result<Vec<ProcessedMidiEvent>, ScaleSnapError> {
        use ProcessedMidiEvent as E;
        let mut out = Vec::new();
        let ids: Vec<u64> = self.voices.values().filter(|v| !v.6).map(|v| v.0).collect();
        for id in ids {
            let Some(v) = self.voices.get(&id).copied() else {
                continue;
            };
            let target =
                match self
                    .config
                    .eval(v.2, &self.active_scale, self.active_chord.as_ref())?
                {
                    Some(t) if t != v.3 => t,
                    Some(_) => continue,
                    None => v.3,
                };
            match self.config.switch_policy {
                RealtimeSwitchPolicy::HoldSustainedNotes => {
                    self.stats.sustained_notes_held += 1;
                    out.push(E::SustainedNoteHeld(id, tick, v.3, target));
                }
                RealtimeSwitchPolicy::RetuneViaPitchBend => {
                    let delta = i32::from(target) - i32::from(v.3);
                    self.stats.pitch_bend_retunes += 1;
                    let bend = (f64::from(delta) / self.config.pitch_bend_range_semitones)
                        .clamp(-1.0, 1.0);
                    out.push(E::PitchBendRetune(id, tick, v.1, target, bend));
                }
                RealtimeSwitchPolicy::GracefulRetrigger
                    if self.is_busy(v.1, target) || target == v.3 =>
                {
                    self.stats.sustained_notes_held += 1;
                    out.push(E::SustainedNoteHeld(id, tick, v.3, target));
                }
                RealtimeSwitchPolicy::GracefulRetrigger => {
                    self.release_occ(v.1, v.3, id);
                    self.occupancy.entry((v.1, target)).or_default().insert(id);
                    self.voices
                        .insert(id, ActiveVoice(v.0, v.1, v.2, target, v.4, v.5, false));
                    self.stats.graceful_retriggers += 1;
                    out.push(E::NoteOff(v.0, tick, v.1, v.3));
                    out.push(E::NoteOn(v.0, tick, v.1, target, v.4));
                }
            }
        }
        Ok(out)
    }

    fn is_busy(&self, ch: u8, note: u8) -> bool {
        self.occupancy
            .get(&(ch, note))
            .is_some_and(|s| !s.is_empty())
    }

    fn release_occ(&mut self, channel: u8, note: u8, voice_id: u64) {
        if let Some(set) = self.occupancy.get_mut(&(channel, note)) {
            set.remove(&voice_id);
            if set.is_empty() {
                self.occupancy.remove(&(channel, note));
            }
        }
    }
}

fn find_down_up<F: Fn(PitchClass) -> bool>(
    note: u8,
    pred: F,
) -> (Option<(u8, u8)>, Option<(u8, u8)>) {
    let down = (1..=OCTAVE).find_map(|s| {
        note.checked_sub(s)
            .filter(|&c| PitchClass::from_u8(c % 12).is_ok_and(&pred))
            .map(|c| (c, s))
    });
    let up = (1..=OCTAVE).find_map(|s| {
        note.checked_add(s)
            .filter(|&c| c <= MIDI_MAX && PitchClass::from_u8(c % 12).is_ok_and(&pred))
            .map(|c| (c, s))
    });
    (down, up)
}

fn pick_nearest(
    down: Option<(u8, u8)>,
    up: Option<(u8, u8)>,
    root: PitchClass,
    policy: TieBreakPolicy,
) -> (Option<u8>, bool) {
    match (down, up) {
        (Some((dn, dd)), Some((_, ud))) if dd < ud => (Some(dn), false),
        (Some((_, dd)), Some((un, ud))) if ud < dd => (Some(un), false),
        (Some((dn, _)), Some((un, _))) => (resolve_tie(dn, un, root, policy), true),
        (Some((dn, _)), None) => (Some(dn), false),
        (None, Some((un, _))) => (Some(un), false),
        (None, None) => (None, false),
    }
}

fn resolve_tie(lower: u8, upper: u8, root: PitchClass, policy: TieBreakPolicy) -> Option<u8> {
    match policy {
        TieBreakPolicy::RoundUp => Some(upper),
        TieBreakPolicy::RoundDown => Some(lower),
        TieBreakPolicy::MuteOnTie => None,
        TieBreakPolicy::PreferRoot | TieBreakPolicy::PreferFifth => {
            let anchor = if policy == TieBreakPolicy::PreferRoot {
                root
            } else {
                root.transpose_semitones(7)
            };
            let (lo, hi) = (
                PitchClass::from_midi(lower).ok()?,
                PitchClass::from_midi(upper).ok()?,
            );
            Some(
                if anchor.shortest_distance_to(lo) <= anchor.shortest_distance_to(hi) {
                    lower
                } else {
                    upper
                },
            )
        }
    }
}

fn check_midi(note: u8) -> Result<(), ScaleSnapError> {
    check_param("音高", note, MIDI_MAX)
}
fn check_param(field: &'static str, value: u8, max: u8) -> Result<(), ScaleSnapError> {
    (value <= max)
        .then_some(())
        .ok_or(ScaleSnapError::InvalidMidiParam(field, value, max))
}
fn check_range(lo: u8, hi: u8) -> Result<(), ScaleSnapError> {
    (lo <= hi && hi <= MIDI_MAX)
        .then_some(())
        .ok_or(ScaleSnapError::InvalidRangeBounds(lo, hi))
}
fn check_steps(steps: i32) -> Result<(), ScaleSnapError> {
    (steps.abs() <= MAX_STEPS)
        .then_some(())
        .ok_or(ScaleSnapError::TransposeStepsOutOfRange(steps, MAX_STEPS))
}

fn mask_err(k: &'static str, m: u16, d: &'static str) -> ScaleSnapError {
    ScaleSnapError::InvalidBitMask(k, m, d)
}

fn tl_err(msg: &'static str, a: u64, b: u64) -> ScaleSnapError {
    ScaleSnapError::InvalidTimeline(msg, a, b)
}
