use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GuitarSpecError {
    InvalidStringCount { count: usize },
    InvalidStringIndex { index: u8, string_count: u8 },
    InvalidFret { fret: u8, max_fret: u8 },
    InvalidMaxFret { max_fret: u8 },
    InvalidMidiNote { note: u8 },
    InvalidPitchClass { pitch_class: u8 },
    EmptyChord,
    InvalidChordSpan { max_span: u8 },
    InvalidMaxFingers { max_fingers: u8 },
    InvalidFretWindow { min_fret: u8, max_fret: u8 },
    InvalidActiveStringRange { min_active: u8, string_count: u8 },
    InvalidSpread { message: String },
    InvalidVelocityCurve { message: String },
    InvalidChokeConfig { message: String },
    NoVoicingFound,
    UnsortedEvents,
}

impl fmt::Display for GuitarSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStringCount { count } => {
                write!(f, "不支持的吉他弦数 {count}，仅支持 6 弦或 7 弦")
            }
            Self::InvalidStringIndex {
                index,
                string_count,
            } => {
                write!(
                    f,
                    "弦索引 {index} 超出范围，有效范围为 0 到 {}",
                    string_count.saturating_sub(1)
                )
            }
            Self::InvalidFret { fret, max_fret } => {
                write!(f, "品格 {fret} 超出范围，最大品格为 {max_fret}")
            }
            Self::InvalidMaxFret { max_fret } => {
                write!(f, "最大品格数 {max_fret} 无效，有效范围为 12 到 27")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "音符编号 {note} 超出范围，有效范围为 0 到 127")
            }
            Self::InvalidPitchClass { pitch_class } => {
                write!(f, "音级 {pitch_class} 无效，有效范围为 0 到 11")
            }
            Self::EmptyChord => write!(f, "和弦目标音级集合不能为空"),
            Self::InvalidChordSpan { max_span } => {
                write!(f, "把位跨度上限 {max_span} 无效，有效范围为 0 到 6")
            }
            Self::InvalidMaxFingers { max_fingers } => {
                write!(f, "最大按弦手指数 {max_fingers} 无效，有效范围为 1 到 4")
            }
            Self::InvalidFretWindow { min_fret, max_fret } => {
                write!(
                    f,
                    "把位窗口无效，起始品格 {min_fret} 大于结束品格 {max_fret}"
                )
            }
            Self::InvalidActiveStringRange {
                min_active,
                string_count,
            } => {
                write!(
                    f,
                    "最少发声弦数 {min_active} 无效，有效范围为 1 到 {string_count}"
                )
            }
            Self::InvalidSpread { message } => write!(f, "扫弦时序参数无效：{message}"),
            Self::InvalidVelocityCurve { message } => write!(f, "力度衰减曲线无效：{message}"),
            Self::InvalidChokeConfig { message } => write!(f, "同弦截断规则无效：{message}"),
            Self::NoVoicingFound => write!(f, "在当前定弦与把位约束下未找到可用和弦指型"),
            Self::UnsortedEvents => write!(f, "输入拨弦事件未按触发时间升序排列"),
        }
    }
}

impl Error for GuitarSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StringCount {
    Six,
    Seven,
}

impl StringCount {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Six => 6,
            Self::Seven => 7,
        }
    }

    pub fn as_usize(self) -> usize {
        self.as_u8() as usize
    }

    pub fn from_usize(count: usize) -> Result<Self, GuitarSpecError> {
        match count {
            6 => Ok(Self::Six),
            7 => Ok(Self::Seven),
            _ => Err(GuitarSpecError::InvalidStringCount { count }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TuningPreset {
    Standard6,
    DropD,
    EbStandard,
    DStandard,
    DropC,
    OpenG,
    Dadgad,
    Standard7,
    DropA,
    AStandard,
}

impl TuningPreset {
    pub fn name(self) -> &'static str {
        match self {
            Self::Standard6 => "标准六弦",
            Self::DropD => "降D六弦",
            Self::EbStandard => "降半音六弦",
            Self::DStandard => "全降D六弦",
            Self::DropC => "降C六弦",
            Self::OpenG => "开放G六弦",
            Self::Dadgad => "DADGAD六弦",
            Self::Standard7 => "标准七弦",
            Self::DropA => "降A七弦",
            Self::AStandard => "全降A七弦",
        }
    }

    pub fn string_count(self) -> StringCount {
        match self {
            Self::Standard6
            | Self::DropD
            | Self::EbStandard
            | Self::DStandard
            | Self::DropC
            | Self::OpenG
            | Self::Dadgad => StringCount::Six,
            Self::Standard7 | Self::DropA | Self::AStandard => StringCount::Seven,
        }
    }

    pub fn open_pitches(self) -> Vec<u8> {
        match self {
            Self::Standard6 => vec![40, 45, 50, 55, 59, 64],
            Self::DropD => vec![38, 45, 50, 55, 59, 64],
            Self::EbStandard => vec![39, 44, 49, 54, 58, 63],
            Self::DStandard => vec![38, 43, 48, 53, 57, 62],
            Self::DropC => vec![36, 43, 48, 53, 57, 62],
            Self::OpenG => vec![38, 43, 50, 55, 59, 62],
            Self::Dadgad => vec![38, 45, 50, 55, 57, 62],
            Self::Standard7 => vec![35, 40, 45, 50, 55, 59, 64],
            Self::DropA => vec![33, 40, 45, 50, 55, 59, 64],
            Self::AStandard => vec![33, 38, 43, 48, 53, 57, 62],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FretCell {
    pub string_index: u8,
    pub fret: u8,
    pub midi_note: u8,
    pub pitch_class: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuitarTuning {
    name: String,
    open_pitches: Vec<u8>,
    max_fret: u8,
}

impl GuitarTuning {
    pub fn from_preset(preset: TuningPreset, max_fret: u8) -> Result<Self, GuitarSpecError> {
        Self::custom(preset.name(), preset.open_pitches(), max_fret)
    }

    pub fn custom(
        name: &str,
        open_pitches: Vec<u8>,
        max_fret: u8,
    ) -> Result<Self, GuitarSpecError> {
        let _ = StringCount::from_usize(open_pitches.len())?;
        if !(12..=27).contains(&max_fret) {
            return Err(GuitarSpecError::InvalidMaxFret { max_fret });
        }
        for note in &open_pitches {
            if *note > 127 || note.saturating_add(max_fret) > 127 {
                return Err(GuitarSpecError::InvalidMidiNote { note: *note });
            }
        }
        Ok(Self {
            name: name.to_string(),
            open_pitches,
            max_fret,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn string_count(&self) -> u8 {
        self.open_pitches.len() as u8
    }

    pub fn max_fret(&self) -> u8 {
        self.max_fret
    }

    pub fn open_pitches(&self) -> &[u8] {
        &self.open_pitches
    }

    pub fn pitch_at(&self, string_index: u8, fret: u8) -> Result<u8, GuitarSpecError> {
        let open = self.open_pitches.get(string_index as usize).ok_or(
            GuitarSpecError::InvalidStringIndex {
                index: string_index,
                string_count: self.string_count(),
            },
        )?;
        if fret > self.max_fret {
            return Err(GuitarSpecError::InvalidFret {
                fret,
                max_fret: self.max_fret,
            });
        }
        let note = open.saturating_add(fret);
        if note > 127 {
            return Err(GuitarSpecError::InvalidMidiNote { note });
        }
        Ok(note)
    }

    pub fn fret_table(&self) -> BTreeMap<u8, Vec<FretCell>> {
        let mut table = BTreeMap::new();
        for (idx, open) in self.open_pitches.iter().enumerate() {
            let string_index = idx as u8;
            let mut cells = Vec::with_capacity(self.max_fret as usize + 1);
            for fret in 0..=self.max_fret {
                let midi_note = open.saturating_add(fret);
                cells.push(FretCell {
                    string_index,
                    fret,
                    midi_note,
                    pitch_class: midi_note % 12,
                });
            }
            table.insert(string_index, cells);
        }
        table
    }

    pub fn positions_for_pitch_class(
        &self,
        pitch_class: u8,
        min_fret: u8,
        max_fret: u8,
    ) -> Result<Vec<FretCell>, GuitarSpecError> {
        if pitch_class >= 12 {
            return Err(GuitarSpecError::InvalidPitchClass { pitch_class });
        }
        if min_fret > max_fret {
            return Err(GuitarSpecError::InvalidFretWindow { min_fret, max_fret });
        }
        if max_fret > self.max_fret {
            return Err(GuitarSpecError::InvalidFret {
                fret: max_fret,
                max_fret: self.max_fret,
            });
        }
        let mut out = Vec::new();
        for (idx, open) in self.open_pitches.iter().enumerate() {
            for fret in min_fret..=max_fret {
                let midi_note = open.saturating_add(fret);
                if midi_note % 12 == pitch_class {
                    out.push(FretCell {
                        string_index: idx as u8,
                        fret,
                        midi_note,
                        pitch_class,
                    });
                }
            }
        }
        Ok(out)
    }

    pub fn positions_for_midi_note(&self, midi_note: u8) -> Result<Vec<FretCell>, GuitarSpecError> {
        if midi_note > 127 {
            return Err(GuitarSpecError::InvalidMidiNote { note: midi_note });
        }
        let mut out = Vec::new();
        for (idx, open) in self.open_pitches.iter().enumerate() {
            if midi_note >= *open {
                let fret = midi_note - *open;
                if fret <= self.max_fret {
                    out.push(FretCell {
                        string_index: idx as u8,
                        fret,
                        midi_note,
                        pitch_class: midi_note % 12,
                    });
                }
            }
        }
        Ok(out)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FretAssignment {
    Muted,
    Open,
    Fretted(u8),
}

impl FretAssignment {
    pub fn fret_value(self) -> Option<u8> {
        match self {
            Self::Muted => None,
            Self::Open => Some(0),
            Self::Fretted(fret) => Some(fret),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChordTarget {
    pub root_pitch_class: u8,
    pub pitch_classes: BTreeSet<u8>,
    pub preferred_bass_pitch_class: Option<u8>,
}

impl ChordTarget {
    pub fn new(root_pitch_class: u8, pitch_classes: BTreeSet<u8>) -> Result<Self, GuitarSpecError> {
        if root_pitch_class >= 12 {
            return Err(GuitarSpecError::InvalidPitchClass {
                pitch_class: root_pitch_class,
            });
        }
        if pitch_classes.is_empty() {
            return Err(GuitarSpecError::EmptyChord);
        }
        for pc in &pitch_classes {
            if *pc >= 12 {
                return Err(GuitarSpecError::InvalidPitchClass { pitch_class: *pc });
            }
        }
        Ok(Self {
            root_pitch_class,
            pitch_classes,
            preferred_bass_pitch_class: Some(root_pitch_class),
        })
    }

    pub fn from_intervals(root_pitch_class: u8, intervals: &[u8]) -> Result<Self, GuitarSpecError> {
        if root_pitch_class >= 12 {
            return Err(GuitarSpecError::InvalidPitchClass {
                pitch_class: root_pitch_class,
            });
        }
        if intervals.is_empty() {
            return Err(GuitarSpecError::EmptyChord);
        }
        let mut pcs = BTreeSet::new();
        for interval in intervals {
            pcs.insert((root_pitch_class + (*interval % 12)) % 12);
        }
        Self::new(root_pitch_class, pcs)
    }

    pub fn with_preferred_bass(
        mut self,
        bass_pitch_class: Option<u8>,
    ) -> Result<Self, GuitarSpecError> {
        if let Some(pc) = bass_pitch_class
            && pc >= 12
        {
            return Err(GuitarSpecError::InvalidPitchClass { pitch_class: pc });
        }
        self.preferred_bass_pitch_class = bass_pitch_class;
        Ok(self)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoicingConstraint {
    pub min_fret: u8,
    pub max_fret: u8,
    pub max_span: u8,
    pub max_fingers: u8,
    pub allow_open_strings: bool,
    pub allow_muted_strings: bool,
    pub require_all_pitch_classes: bool,
    pub require_bass_match: bool,
    pub min_active_strings: u8,
    pub max_candidates: usize,
    pub max_search_nodes: usize,
}

impl VoicingConstraint {
    pub fn standard(max_fret: u8) -> Self {
        Self {
            min_fret: 0,
            max_fret,
            max_span: 3,
            max_fingers: 4,
            allow_open_strings: true,
            allow_muted_strings: true,
            require_all_pitch_classes: true,
            require_bass_match: true,
            min_active_strings: 3,
            max_candidates: 8,
            max_search_nodes: 200_000,
        }
    }

    pub fn barre_compact(min_fret: u8, max_fret: u8) -> Self {
        Self {
            min_fret,
            max_fret,
            max_span: 3,
            max_fingers: 4,
            allow_open_strings: false,
            allow_muted_strings: true,
            require_all_pitch_classes: true,
            require_bass_match: true,
            min_active_strings: 4,
            max_candidates: 8,
            max_search_nodes: 200_000,
        }
    }

    pub fn validate(&self, tuning: &GuitarTuning) -> Result<(), GuitarSpecError> {
        if self.min_fret > self.max_fret {
            return Err(GuitarSpecError::InvalidFretWindow {
                min_fret: self.min_fret,
                max_fret: self.max_fret,
            });
        }
        if self.max_fret > tuning.max_fret() {
            return Err(GuitarSpecError::InvalidFret {
                fret: self.max_fret,
                max_fret: tuning.max_fret(),
            });
        }
        if self.max_span > 6 {
            return Err(GuitarSpecError::InvalidChordSpan {
                max_span: self.max_span,
            });
        }
        if !(1..=4).contains(&self.max_fingers) {
            return Err(GuitarSpecError::InvalidMaxFingers {
                max_fingers: self.max_fingers,
            });
        }
        let sc = tuning.string_count();
        if self.min_active_strings == 0 || self.min_active_strings > sc {
            return Err(GuitarSpecError::InvalidActiveStringRange {
                min_active: self.min_active_strings,
                string_count: sc,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoicingSolution {
    pub assignments: Vec<FretAssignment>,
    pub midi_notes: Vec<Option<u8>>,
    pub played_count: u8,
    pub open_count: u8,
    pub fretted_count: u8,
    pub muted_count: u8,
    pub min_fretted_fret: Option<u8>,
    pub max_fretted_fret: Option<u8>,
    pub span: u8,
    pub lowest_midi_note: u8,
    pub highest_midi_note: u8,
    pub bass_matches_target: bool,
    pub penalty_score: u32,
    pub covered_pitch_classes: BTreeSet<u8>,
    pub has_internal_mute: bool,
}

struct SolverCtx<'a> {
    tuning: &'a GuitarTuning,
    target: &'a ChordTarget,
    constraint: &'a VoicingConstraint,
    options_per_string: Vec<Vec<(FretAssignment, Option<u8>)>>,
    visited_nodes: usize,
    solutions: Vec<VoicingSolution>,
}

fn count_internal_mutes(assignments: &[FretAssignment]) -> bool {
    let mut first_active = None;
    let mut last_active = None;
    for (idx, a) in assignments.iter().enumerate() {
        if !matches!(a, FretAssignment::Muted) {
            if first_active.is_none() {
                first_active = Some(idx);
            }
            last_active = Some(idx);
        }
    }
    match (first_active, last_active) {
        (Some(start), Some(end)) => {
            for a in &assignments[start..=end] {
                if matches!(a, FretAssignment::Muted) {
                    return true;
                }
            }
            false
        }
        _ => false,
    }
}

fn build_solution(
    target: &ChordTarget,
    assignments: &[FretAssignment],
    midi_notes: &[Option<u8>],
) -> Option<VoicingSolution> {
    let mut played_count = 0u8;
    let mut open_count = 0u8;
    let mut fretted_count = 0u8;
    let mut muted_count = 0u8;
    let mut min_fretted: Option<u8> = None;
    let mut max_fretted: Option<u8> = None;
    let mut lowest_midi: Option<u8> = None;
    let mut highest_midi: Option<u8> = None;
    let mut covered = BTreeSet::new();

    for (assignment, maybe_midi) in assignments.iter().zip(midi_notes.iter()) {
        match (assignment, maybe_midi) {
            (FretAssignment::Muted, _) => muted_count += 1,
            (FretAssignment::Open, Some(note)) => {
                played_count += 1;
                open_count += 1;
                covered.insert(*note % 12);
                lowest_midi = Some(lowest_midi.map_or(*note, |v| v.min(*note)));
                highest_midi = Some(highest_midi.map_or(*note, |v| v.max(*note)));
            }
            (FretAssignment::Fretted(fret), Some(note)) => {
                played_count += 1;
                fretted_count += 1;
                min_fretted = Some(min_fretted.map_or(*fret, |v| v.min(*fret)));
                max_fretted = Some(max_fretted.map_or(*fret, |v| v.max(*fret)));
                covered.insert(*note % 12);
                lowest_midi = Some(lowest_midi.map_or(*note, |v| v.min(*note)));
                highest_midi = Some(highest_midi.map_or(*note, |v| v.max(*note)));
            }
            _ => {}
        }
    }

    let lowest_midi_note = lowest_midi?;
    let highest_midi_note = highest_midi?;
    let span = match (min_fretted, max_fretted) {
        (Some(lo), Some(hi)) => hi - lo,
        _ => 0,
    };
    let bass_matches_target = match target.preferred_bass_pitch_class {
        Some(pc) => lowest_midi_note % 12 == pc,
        None => true,
    };
    let has_internal_mute = count_internal_mutes(assignments);
    let mut penalty = 0u32;
    penalty += (match min_fretted {
        Some(v) => v,
        None => 0,
    } as u32)
        * 3;
    penalty += (span as u32) * 6;
    penalty += (muted_count as u32) * 4;
    if has_internal_mute {
        penalty += 18;
    }
    if !bass_matches_target {
        penalty += 25;
    }
    penalty += (fretted_count as u32) * 2;
    penalty = penalty.saturating_sub(open_count as u32);
    let missing_pcs = target.pitch_classes.difference(&covered).count() as u32;
    penalty += missing_pcs * 40;
    let first_played = match assignments
        .iter()
        .position(|a| !matches!(a, FretAssignment::Muted))
    {
        Some(v) => v,
        None => 0,
    };
    penalty += (first_played as u32) * 2;

    Some(VoicingSolution {
        assignments: assignments.to_vec(),
        midi_notes: midi_notes.to_vec(),
        played_count,
        open_count,
        fretted_count,
        muted_count,
        min_fretted_fret: min_fretted,
        max_fretted_fret: max_fretted,
        span,
        lowest_midi_note,
        highest_midi_note,
        bass_matches_target,
        penalty_score: penalty,
        covered_pitch_classes: covered,
        has_internal_mute,
    })
}

fn solution_sort_key(s: &VoicingSolution) -> (u32, u8, u8, u8, Vec<FretAssignment>) {
    (
        s.penalty_score,
        match s.min_fretted_fret {
            Some(v) => v,
            None => 0,
        },
        s.span,
        s.muted_count,
        s.assignments.clone(),
    )
}

fn dfs_voicings(
    ctx: &mut SolverCtx<'_>,
    idx: usize,
    cur_assignments: &mut Vec<FretAssignment>,
    cur_midis: &mut Vec<Option<u8>>,
    played_so_far: u8,
    fretted_so_far: u8,
    min_fretted: Option<u8>,
    max_fretted: Option<u8>,
    covered_mask: u16,
) {
    if ctx.visited_nodes >= ctx.constraint.max_search_nodes {
        return;
    }
    ctx.visited_nodes += 1;

    let total_strings = ctx.tuning.string_count() as usize;
    if idx == total_strings {
        if played_so_far < ctx.constraint.min_active_strings {
            return;
        }
        let target_mask = ctx
            .target
            .pitch_classes
            .iter()
            .fold(0u16, |acc, pc| acc | (1u16 << pc));
        if ctx.constraint.require_all_pitch_classes && (covered_mask & target_mask) != target_mask {
            return;
        }
        if let Some(sol) = build_solution(ctx.target, cur_assignments, cur_midis) {
            if ctx.constraint.require_bass_match && !sol.bass_matches_target {
                return;
            }
            ctx.solutions.push(sol);
            if ctx.solutions.len() > ctx.constraint.max_candidates.saturating_mul(4).max(16) {
                ctx.solutions.sort_by_key(solution_sort_key);
                ctx.solutions.truncate(ctx.constraint.max_candidates.max(1));
            }
        }
        return;
    }

    let remaining = (total_strings - idx) as u8;
    if played_so_far + remaining < ctx.constraint.min_active_strings {
        return;
    }
    let target_mask = ctx
        .target
        .pitch_classes
        .iter()
        .fold(0u16, |acc, pc| acc | (1u16 << pc));
    let missing_count = (target_mask & !covered_mask).count_ones() as u8;
    if ctx.constraint.require_all_pitch_classes && missing_count > remaining {
        return;
    }

    let options = ctx.options_per_string[idx].clone();
    for (assignment, maybe_midi) in options {
        let mut next_fretted = fretted_so_far;
        let mut next_min = min_fretted;
        let mut next_max = max_fretted;
        let mut next_played = played_so_far;
        let mut next_mask = covered_mask;

        match assignment {
            FretAssignment::Muted => {}
            FretAssignment::Open => {
                next_played += 1;
                if let Some(note) = maybe_midi {
                    next_mask |= 1u16 << (note % 12);
                }
            }
            FretAssignment::Fretted(fret) => {
                next_played += 1;
                next_fretted += 1;
                if next_fretted > ctx.constraint.max_fingers {
                    continue;
                }
                let lo = min_fretted.map_or(fret, |v| v.min(fret));
                let hi = max_fretted.map_or(fret, |v| v.max(fret));
                if hi - lo > ctx.constraint.max_span {
                    continue;
                }
                next_min = Some(lo);
                next_max = Some(hi);
                if let Some(note) = maybe_midi {
                    next_mask |= 1u16 << (note % 12);
                }
            }
        }

        cur_assignments.push(assignment);
        cur_midis.push(maybe_midi);
        dfs_voicings(
            ctx,
            idx + 1,
            cur_assignments,
            cur_midis,
            next_played,
            next_fretted,
            next_min,
            next_max,
            next_mask,
        );
        cur_assignments.pop();
        cur_midis.pop();
    }
}

pub fn solve_voicings(
    tuning: &GuitarTuning,
    target: &ChordTarget,
    constraint: &VoicingConstraint,
) -> Result<Vec<VoicingSolution>, GuitarSpecError> {
    constraint.validate(tuning)?;
    if constraint.max_candidates == 0 {
        return Ok(Vec::new());
    }

    let mut options_per_string = Vec::with_capacity(tuning.string_count() as usize);
    for (idx, open) in tuning.open_pitches().iter().enumerate() {
        let mut opts = Vec::new();
        if constraint.allow_open_strings && constraint.min_fret == 0 {
            let pc = *open % 12;
            if target.pitch_classes.contains(&pc) {
                opts.push((FretAssignment::Open, Some(*open)));
            }
        }
        let start = constraint.min_fret.max(1);
        for fret in start..=constraint.max_fret {
            let note = open.saturating_add(fret);
            if target.pitch_classes.contains(&(note % 12)) {
                opts.push((FretAssignment::Fretted(fret), Some(note)));
            }
        }
        if constraint.allow_muted_strings {
            opts.push((FretAssignment::Muted, None));
        }
        if opts.is_empty() && idx < tuning.string_count() as usize {
            return Err(GuitarSpecError::NoVoicingFound);
        }
        options_per_string.push(opts);
    }

    let mut ctx = SolverCtx {
        tuning,
        target,
        constraint,
        options_per_string,
        visited_nodes: 0,
        solutions: Vec::new(),
    };
    let mut cur_assignments = Vec::with_capacity(tuning.string_count() as usize);
    let mut cur_midis = Vec::with_capacity(tuning.string_count() as usize);
    dfs_voicings(
        &mut ctx,
        0,
        &mut cur_assignments,
        &mut cur_midis,
        0,
        0,
        None,
        None,
        0,
    );

    if ctx.solutions.is_empty() {
        return Err(GuitarSpecError::NoVoicingFound);
    }

    ctx.solutions.sort_by_key(solution_sort_key);
    ctx.solutions.truncate(constraint.max_candidates);
    Ok(ctx.solutions)
}

pub fn solve_best_voicing(
    tuning: &GuitarTuning,
    target: &ChordTarget,
    constraint: &VoicingConstraint,
) -> Result<VoicingSolution, GuitarSpecError> {
    let mut c = constraint.clone();
    if c.max_candidates == 0 {
        c.max_candidates = 1;
    }
    let list = solve_voicings(tuning, target, &c)?;
    list.into_iter()
        .next()
        .ok_or(GuitarSpecError::NoVoicingFound)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StrumPattern {
    Down,
    Up,
    PalmMuteDown,
    PalmMuteUp,
    DeadMuteDown,
    DeadMuteUp,
    ArpeggioUp,
    ArpeggioDown,
}

impl StrumPattern {
    pub fn is_ascending(self) -> bool {
        matches!(
            self,
            Self::Down | Self::PalmMuteDown | Self::DeadMuteDown | Self::ArpeggioUp
        )
    }

    pub fn is_muted(self) -> bool {
        matches!(
            self,
            Self::PalmMuteDown | Self::PalmMuteUp | Self::DeadMuteDown | Self::DeadMuteUp
        )
    }

    pub fn is_dead_note(self) -> bool {
        matches!(self, Self::DeadMuteDown | Self::DeadMuteUp)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VelocityCurve {
    Flat,
    LinearDecay {
        end_ratio_permille: u16,
    },
    ExponentialDecay {
        half_life_permille: u16,
        floor_permille: u16,
    },
    ConcaveAccent {
        peak_ratio_permille: u16,
        edge_ratio_permille: u16,
    },
    ConvexDip {
        edge_ratio_permille: u16,
        center_ratio_permille: u16,
    },
}

impl VelocityCurve {
    pub fn validate(&self) -> Result<(), GuitarSpecError> {
        match *self {
            Self::Flat => Ok(()),
            Self::LinearDecay { end_ratio_permille } => {
                if end_ratio_permille > 1000 {
                    return Err(GuitarSpecError::InvalidVelocityCurve {
                        message: "线性衰减终点比例必须在 0 到 1000 之间".to_string(),
                    });
                }
                Ok(())
            }
            Self::ExponentialDecay {
                half_life_permille,
                floor_permille,
            } => {
                if !(50..=1000).contains(&half_life_permille) {
                    return Err(GuitarSpecError::InvalidVelocityCurve {
                        message: "指数衰减半衰期比例必须在 50 到 1000 之间".to_string(),
                    });
                }
                if floor_permille > 1000 {
                    return Err(GuitarSpecError::InvalidVelocityCurve {
                        message: "指数衰减下限比例必须在 0 到 1000 之间".to_string(),
                    });
                }
                Ok(())
            }
            Self::ConcaveAccent {
                peak_ratio_permille,
                edge_ratio_permille,
            } => {
                if peak_ratio_permille > 1000 || edge_ratio_permille > 1000 {
                    return Err(GuitarSpecError::InvalidVelocityCurve {
                        message: "凸起强调曲线比例必须在 0 到 1000 之间".to_string(),
                    });
                }
                Ok(())
            }
            Self::ConvexDip {
                edge_ratio_permille,
                center_ratio_permille,
            } => {
                if edge_ratio_permille > 1000 || center_ratio_permille > 1000 {
                    return Err(GuitarSpecError::InvalidVelocityCurve {
                        message: "凹陷曲线比例必须在 0 到 1000 之间".to_string(),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn evaluate_permille(&self, progress_permille: u16) -> u16 {
        let p = (progress_permille.min(1000) as f64) / 1000.0;
        let ratio = match *self {
            Self::Flat => 1.0,
            Self::LinearDecay { end_ratio_permille } => {
                let end = (end_ratio_permille.min(1000) as f64) / 1000.0;
                1.0 + (end - 1.0) * p
            }
            Self::ExponentialDecay {
                half_life_permille,
                floor_permille,
            } => {
                let hl = (half_life_permille.clamp(50, 1000) as f64) / 1000.0;
                let floor = (floor_permille.min(1000) as f64) / 1000.0;
                let decay = (0.5_f64).powf(p / hl);
                floor + (1.0 - floor) * decay
            }
            Self::ConcaveAccent {
                peak_ratio_permille,
                edge_ratio_permille,
            } => {
                let peak = (peak_ratio_permille.min(1000) as f64) / 1000.0;
                let edge = (edge_ratio_permille.min(1000) as f64) / 1000.0;
                let bell = 1.0 - (2.0 * p - 1.0).powi(2);
                edge + (peak - edge) * bell
            }
            Self::ConvexDip {
                edge_ratio_permille,
                center_ratio_permille,
            } => {
                let edge = (edge_ratio_permille.min(1000) as f64) / 1000.0;
                let center = (center_ratio_permille.min(1000) as f64) / 1000.0;
                let dish = (2.0 * p - 1.0).powi(2);
                center + (edge - center) * dish
            }
        };
        (ratio.clamp(0.0, 1.0) * 1000.0).round() as u16
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrumSpec {
    pub pattern: StrumPattern,
    pub total_spread_ticks: u32,
    pub base_duration_ticks: u32,
    pub base_velocity: u8,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub mute_gate_permille: u16,
    pub dead_mute_velocity_permille: u16,
    pub curve: VelocityCurve,
    pub skew_permille: i16,
}

impl StrumSpec {
    pub fn validate(&self) -> Result<(), GuitarSpecError> {
        if self.base_duration_ticks == 0 {
            return Err(GuitarSpecError::InvalidSpread {
                message: "基础音符时值必须大于 0".to_string(),
            });
        }
        if self.base_velocity == 0 || self.base_velocity > 127 {
            return Err(GuitarSpecError::InvalidSpread {
                message: "基础力度必须在 1 到 127 之间".to_string(),
            });
        }
        if self.min_velocity == 0
            || self.max_velocity > 127
            || self.min_velocity > self.max_velocity
        {
            return Err(GuitarSpecError::InvalidSpread {
                message: "最小与最大力度范围无效".to_string(),
            });
        }
        if !(50..=1000).contains(&self.mute_gate_permille) {
            return Err(GuitarSpecError::InvalidSpread {
                message: "闷音门限比例必须在 50 到 1000 之间".to_string(),
            });
        }
        if !(50..=1000).contains(&self.dead_mute_velocity_permille) {
            return Err(GuitarSpecError::InvalidSpread {
                message: "制音哑弦力度比例必须在 50 到 1000 之间".to_string(),
            });
        }
        if !(-500..=500).contains(&self.skew_permille) {
            return Err(GuitarSpecError::InvalidSpread {
                message: "扫弦时序偏斜比例必须在 -500 到 500 之间".to_string(),
            });
        }
        self.curve.validate()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledNote {
    pub string_index: u8,
    pub fret: u8,
    pub midi_note: u8,
    pub onset_tick: u32,
    pub duration_ticks: u32,
    pub velocity: u8,
    pub stroke_order: u8,
    pub muted: bool,
    pub dead_note: bool,
}

fn skewed_offset(spread: u32, index: usize, count: usize, skew_permille: i16) -> u32 {
    if count <= 1 || spread == 0 {
        return 0;
    }
    let t = (index as f64) / ((count - 1) as f64);
    let skew = (skew_permille as f64) / 1000.0;
    let exponent = if skew >= 0.0 {
        1.0 + skew * 2.0
    } else {
        1.0 / (1.0 - skew * 2.0)
    };
    let warped = t.powf(exponent);
    (warped * (spread as f64)).round() as u32
}

pub fn schedule_strum_events(
    voicing: &VoicingSolution,
    start_tick: u32,
    spec: &StrumSpec,
) -> Result<Vec<ScheduledNote>, GuitarSpecError> {
    spec.validate()?;

    let mut active_strings = Vec::new();
    for (idx, (assignment, maybe_midi)) in voicing
        .assignments
        .iter()
        .zip(voicing.midi_notes.iter())
        .enumerate()
    {
        if let (Some(fret), Some(midi_note)) = (assignment.fret_value(), maybe_midi) {
            active_strings.push((idx as u8, fret, *midi_note));
        }
    }

    if active_strings.is_empty() {
        return Err(GuitarSpecError::NoVoicingFound);
    }

    if !spec.pattern.is_ascending() {
        active_strings.reverse();
    }

    let count = active_strings.len();
    let muted = spec.pattern.is_muted();
    let dead_note = spec.pattern.is_dead_note();
    let duration_ticks = if dead_note {
        ((spec.base_duration_ticks as u64).saturating_mul(spec.mute_gate_permille.min(350) as u64)
            / 1000)
            .max(1) as u32
    } else if muted {
        ((spec.base_duration_ticks as u64).saturating_mul(spec.mute_gate_permille as u64) / 1000)
            .max(1) as u32
    } else {
        spec.base_duration_ticks
    };

    let mut notes = Vec::with_capacity(count);
    for (order, (string_index, fret, midi_note)) in active_strings.into_iter().enumerate() {
        let offset = skewed_offset(spec.total_spread_ticks, order, count, spec.skew_permille);
        let progress_permille = if count <= 1 {
            0
        } else {
            ((order as u32) * 1000 / ((count - 1) as u32)) as u16
        };
        let curve_factor = spec.curve.evaluate_permille(progress_permille);
        let mut vel = ((spec.base_velocity as u32) * (curve_factor as u32) + 500) / 1000;
        if dead_note {
            vel = (vel * (spec.dead_mute_velocity_permille as u32) + 500) / 1000;
        }
        let velocity = vel.clamp(spec.min_velocity as u32, spec.max_velocity as u32) as u8;
        notes.push(ScheduledNote {
            string_index,
            fret,
            midi_note,
            onset_tick: start_tick.saturating_add(offset),
            duration_ticks,
            velocity,
            stroke_order: order as u8,
            muted,
            dead_note,
        });
    }

    Ok(notes)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChokePolicy {
    ImmediateCut,
    PreCutGap { gap_ticks: u32 },
    CrossFadeRelease { tail_ticks: u32 },
}

impl ChokePolicy {
    pub fn validate(&self) -> Result<(), GuitarSpecError> {
        match *self {
            Self::ImmediateCut => Ok(()),
            Self::PreCutGap { gap_ticks } => {
                if gap_ticks > 960 {
                    return Err(GuitarSpecError::InvalidChokeConfig {
                        message: "提前截断间隔过大，最大允许 960 tick".to_string(),
                    });
                }
                Ok(())
            }
            Self::CrossFadeRelease { tail_ticks } => {
                if tail_ticks > 960 {
                    return Err(GuitarSpecError::InvalidChokeConfig {
                        message: "交叉释音尾音过长，最大允许 960 tick".to_string(),
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveStringVoice {
    pub note_index: usize,
    pub midi_note: u8,
    pub onset_tick: u32,
    pub end_tick: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChokeRecord {
    pub string_index: u8,
    pub choked_midi_note: u8,
    pub choked_onset_tick: u32,
    pub original_end_tick: u32,
    pub new_end_tick: u32,
    pub choked_by_midi_note: u8,
    pub choke_trigger_tick: u32,
    pub truncated_ticks: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChokeResolution {
    pub notes: Vec<ScheduledNote>,
    pub chokes: Vec<ChokeRecord>,
    pub active_by_string: BTreeMap<u8, ActiveStringVoice>,
}

pub fn resolve_same_string_chokes(
    notes: &[ScheduledNote],
    policy: ChokePolicy,
) -> Result<ChokeResolution, GuitarSpecError> {
    policy.validate()?;

    for pair in notes.windows(2) {
        if pair[1].onset_tick < pair[0].onset_tick {
            return Err(GuitarSpecError::UnsortedEvents);
        }
    }

    let mut resolved = notes.to_vec();
    let mut chokes = Vec::new();
    let mut active_by_string: BTreeMap<u8, ActiveStringVoice> = BTreeMap::new();

    for idx in 0..resolved.len() {
        let string_index = resolved[idx].string_index;
        let onset = resolved[idx].onset_tick;
        let midi_note = resolved[idx].midi_note;
        let end = onset.saturating_add(resolved[idx].duration_ticks);

        if let Some(prev) = active_by_string.get(&string_index).cloned() {
            let cut_target = match policy {
                ChokePolicy::ImmediateCut => onset,
                ChokePolicy::PreCutGap { gap_ticks } => onset.saturating_sub(gap_ticks),
                ChokePolicy::CrossFadeRelease { tail_ticks } => onset.saturating_add(tail_ticks),
            };
            if prev.end_tick > cut_target {
                let new_end = cut_target.max(prev.onset_tick);
                let truncated = prev.end_tick.saturating_sub(new_end);
                resolved[prev.note_index].duration_ticks = new_end.saturating_sub(prev.onset_tick);
                chokes.push(ChokeRecord {
                    string_index,
                    choked_midi_note: prev.midi_note,
                    choked_onset_tick: prev.onset_tick,
                    original_end_tick: prev.end_tick,
                    new_end_tick: new_end,
                    choked_by_midi_note: midi_note,
                    choke_trigger_tick: onset,
                    truncated_ticks: truncated,
                });
            }
        }

        active_by_string.insert(
            string_index,
            ActiveStringVoice {
                note_index: idx,
                midi_note,
                onset_tick: onset,
                end_tick: end,
            },
        );
    }

    Ok(ChokeResolution {
        notes: resolved,
        chokes,
        active_by_string,
    })
}

#[cfg(test)]
mod tests;
