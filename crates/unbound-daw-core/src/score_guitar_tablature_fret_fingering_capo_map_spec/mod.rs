use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub type TabResult<T> = Result<T, TablatureError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TablatureError {
    EmptyTuning,
    InvalidStringCount {
        count: usize,
    },
    InvalidMidiPitch {
        pitch: u8,
    },
    InvalidFretRange {
        min_fret: u8,
        max_fret: u8,
    },
    InvalidCapo {
        capo_fret: u8,
        max_frets: u8,
    },
    InvalidHandSpan {
        span: u8,
    },
    InvalidPartialCapoMask {
        string_index: usize,
        string_count: usize,
    },
    OutOfRangeNote {
        midi_pitch: u8,
        min_pitch: u8,
        max_pitch: u8,
    },
    EmptySequence,
    UnplayableEvent {
        tick: u64,
        reason: String,
    },
    InvalidStringIndex {
        string_index: usize,
        string_count: usize,
    },
    FretBelowCapo {
        string_index: usize,
        abs_fret: u8,
        capo_fret: u8,
    },
    ConflictingChordFrets {
        tick: u64,
        string_index: usize,
    },
    InvalidWeight {
        name: String,
        value: String,
    },
    EmptyNoteList {
        tick: u64,
    },
    PitchMismatch {
        tick: u64,
        expected: u8,
        actual: u8,
    },
    SpanExceeded {
        tick: u64,
        actual: u8,
        limit: u8,
    },
}

impl fmt::Display for TablatureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTuning => write!(f, "调弦配置不能为空"),
            Self::InvalidStringCount { count } => {
                write!(f, "琴弦数量非法：{count}，有效范围为 1 至 12 弦")
            }
            Self::InvalidMidiPitch { pitch } => {
                write!(f, "MIDI 音高超出有效范围：{pitch}，允许范围为 0 至 127")
            }
            Self::InvalidFretRange { min_fret, max_fret } => {
                write!(f, "品格范围非法：起始品 {min_fret}，结束品 {max_fret}")
            }
            Self::InvalidCapo {
                capo_fret,
                max_frets,
            } => {
                write!(
                    f,
                    "变调夹品位非法：第 {capo_fret} 品，当前乐器最高品格为 {max_frets}"
                )
            }
            Self::InvalidHandSpan { span } => {
                write!(f, "手部最大跨度非法：{span}，有效范围为 1 至 8 品")
            }
            Self::InvalidPartialCapoMask {
                string_index,
                string_count,
            } => {
                write!(
                    f,
                    "局部变调夹覆盖弦索引越界：{string_index}，当前乐器共 {string_count} 弦"
                )
            }
            Self::OutOfRangeNote {
                midi_pitch,
                min_pitch,
                max_pitch,
            } => {
                write!(
                    f,
                    "音符音高 {midi_pitch} 超出当前调弦与变调夹音域 [{min_pitch}, {max_pitch}]"
                )
            }
            Self::EmptySequence => write!(f, "待求解的音符事件序列不能为空"),
            Self::UnplayableEvent { tick, reason } => {
                write!(f, "时刻 {tick} 的事件无法求解合法指法：{reason}")
            }
            Self::InvalidStringIndex {
                string_index,
                string_count,
            } => {
                write!(
                    f,
                    "琴弦索引越界：{string_index}，当前乐器共 {string_count} 弦"
                )
            }
            Self::FretBelowCapo {
                string_index,
                abs_fret,
                capo_fret,
            } => {
                write!(
                    f,
                    "第 {string_index} 弦绝对品格 {abs_fret} 低于变调夹品位 {capo_fret}"
                )
            }
            Self::ConflictingChordFrets { tick, string_index } => {
                write!(f, "时刻 {tick} 的第 {string_index} 弦被分配了多个冲突音符")
            }
            Self::InvalidWeight { name, value } => {
                write!(f, "代价权重 {name} 取值非法：{value}")
            }
            Self::EmptyNoteList { tick } => {
                write!(f, "时刻 {tick} 的事件不包含任何音符")
            }
            Self::PitchMismatch {
                tick,
                expected,
                actual,
            } => {
                write!(f, "时刻 {tick} 音高不一致：期望 {expected}，实际 {actual}")
            }
            Self::SpanExceeded {
                tick,
                actual,
                limit,
            } => {
                write!(f, "时刻 {tick} 指法跨度 {actual} 超出上限 {limit}")
            }
        }
    }
}

impl Error for TablatureError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InstrumentKind {
    Guitar6,
    Guitar7,
    Guitar8,
    Bass4,
    Bass5,
    Bass6,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TuningPresetKind {
    StandardGuitar,
    DropD,
    DropC,
    OpenG,
    OpenD,
    Dadgad,
    HalfStepDown,
    WholeStepDown,
    Standard7String,
    DropA7,
    Standard8String,
    StandardBass4,
    DropDBass4,
    StandardBass5,
    StandardBass6,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuningSpec {
    pub id: String,
    pub name: String,
    pub instrument: InstrumentKind,
    pub preset: TuningPresetKind,
    pub open_pitches: Vec<u8>,
    pub max_frets: u8,
}

impl TuningSpec {
    pub fn from_preset(preset: TuningPresetKind) -> Self {
        match preset {
            TuningPresetKind::StandardGuitar => Self {
                id: String::from("guitar_6_standard"),
                name: String::from("六弦吉他标准调弦"),
                instrument: InstrumentKind::Guitar6,
                preset,
                open_pitches: vec![40, 45, 50, 55, 59, 64],
                max_frets: 24,
            },
            TuningPresetKind::DropD => Self {
                id: String::from("guitar_6_drop_d"),
                name: String::from("六弦吉他 Drop D"),
                instrument: InstrumentKind::Guitar6,
                preset,
                open_pitches: vec![38, 45, 50, 55, 59, 64],
                max_frets: 24,
            },
            TuningPresetKind::DropC => Self {
                id: String::from("guitar_6_drop_c"),
                name: String::from("六弦吉他 Drop C"),
                instrument: InstrumentKind::Guitar6,
                preset,
                open_pitches: vec![36, 43, 48, 53, 57, 62],
                max_frets: 24,
            },
            TuningPresetKind::OpenG => Self {
                id: String::from("guitar_6_open_g"),
                name: String::from("六弦吉他 Open G"),
                instrument: InstrumentKind::Guitar6,
                preset,
                open_pitches: vec![38, 43, 50, 55, 59, 62],
                max_frets: 22,
            },
            TuningPresetKind::OpenD => Self {
                id: String::from("guitar_6_open_d"),
                name: String::from("六弦吉他 Open D"),
                instrument: InstrumentKind::Guitar6,
                preset,
                open_pitches: vec![38, 45, 50, 54, 57, 62],
                max_frets: 22,
            },
            TuningPresetKind::Dadgad => Self {
                id: String::from("guitar_6_dadgad"),
                name: String::from("六弦吉他 DADGAD"),
                instrument: InstrumentKind::Guitar6,
                preset,
                open_pitches: vec![38, 45, 50, 55, 57, 62],
                max_frets: 22,
            },
            TuningPresetKind::HalfStepDown => Self {
                id: String::from("guitar_6_eb_standard"),
                name: String::from("六弦吉他降半音"),
                instrument: InstrumentKind::Guitar6,
                preset,
                open_pitches: vec![39, 44, 49, 54, 58, 63],
                max_frets: 24,
            },
            TuningPresetKind::WholeStepDown => Self {
                id: String::from("guitar_6_d_standard"),
                name: String::from("六弦吉他降全音"),
                instrument: InstrumentKind::Guitar6,
                preset,
                open_pitches: vec![38, 43, 48, 53, 57, 62],
                max_frets: 24,
            },
            TuningPresetKind::Standard7String => Self {
                id: String::from("guitar_7_standard"),
                name: String::from("七弦吉他标准调弦"),
                instrument: InstrumentKind::Guitar7,
                preset,
                open_pitches: vec![35, 40, 45, 50, 55, 59, 64],
                max_frets: 24,
            },
            TuningPresetKind::DropA7 => Self {
                id: String::from("guitar_7_drop_a"),
                name: String::from("七弦吉他 Drop A"),
                instrument: InstrumentKind::Guitar7,
                preset,
                open_pitches: vec![33, 40, 45, 50, 55, 59, 64],
                max_frets: 24,
            },
            TuningPresetKind::Standard8String => Self {
                id: String::from("guitar_8_standard"),
                name: String::from("八弦吉他标准调弦"),
                instrument: InstrumentKind::Guitar8,
                preset,
                open_pitches: vec![30, 35, 40, 45, 50, 55, 59, 64],
                max_frets: 24,
            },
            TuningPresetKind::StandardBass4 => Self {
                id: String::from("bass_4_standard"),
                name: String::from("四弦贝斯标准调弦"),
                instrument: InstrumentKind::Bass4,
                preset,
                open_pitches: vec![28, 33, 38, 43],
                max_frets: 24,
            },
            TuningPresetKind::DropDBass4 => Self {
                id: String::from("bass_4_drop_d"),
                name: String::from("四弦贝斯 Drop D"),
                instrument: InstrumentKind::Bass4,
                preset,
                open_pitches: vec![26, 33, 38, 43],
                max_frets: 24,
            },
            TuningPresetKind::StandardBass5 => Self {
                id: String::from("bass_5_standard"),
                name: String::from("五弦贝斯标准调弦"),
                instrument: InstrumentKind::Bass5,
                preset,
                open_pitches: vec![23, 28, 33, 38, 43],
                max_frets: 24,
            },
            TuningPresetKind::StandardBass6 => Self {
                id: String::from("bass_6_standard"),
                name: String::from("六弦贝斯标准调弦"),
                instrument: InstrumentKind::Bass6,
                preset,
                open_pitches: vec![23, 28, 33, 38, 43, 48],
                max_frets: 24,
            },
            TuningPresetKind::Custom => Self {
                id: String::from("custom"),
                name: String::from("自定义调弦"),
                instrument: InstrumentKind::Custom,
                preset,
                open_pitches: vec![40, 45, 50, 55, 59, 64],
                max_frets: 24,
            },
        }
    }

    pub fn custom(
        id: impl Into<String>,
        name: impl Into<String>,
        open_pitches: Vec<u8>,
        max_frets: u8,
    ) -> TabResult<Self> {
        let spec = Self {
            id: id.into(),
            name: name.into(),
            instrument: InstrumentKind::Custom,
            preset: TuningPresetKind::Custom,
            open_pitches,
            max_frets,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> TabResult<()> {
        if self.open_pitches.is_empty() {
            return Err(TablatureError::EmptyTuning);
        }
        if self.open_pitches.len() > 12 {
            return Err(TablatureError::InvalidStringCount {
                count: self.open_pitches.len(),
            });
        }
        if self.max_frets == 0 || self.max_frets > 36 {
            return Err(TablatureError::InvalidFretRange {
                min_fret: 0,
                max_fret: self.max_frets,
            });
        }
        for &pitch in &self.open_pitches {
            if pitch > 127 {
                return Err(TablatureError::InvalidMidiPitch { pitch });
            }
            if u16::from(pitch) + u16::from(self.max_frets) > 127 {
                return Err(TablatureError::InvalidMidiPitch {
                    pitch: pitch.saturating_add(self.max_frets),
                });
            }
        }
        Ok(())
    }

    pub fn string_count(&self) -> usize {
        self.open_pitches.len()
    }

    pub fn open_pitch(&self, string_index: usize) -> TabResult<u8> {
        self.open_pitches
            .get(string_index)
            .copied()
            .ok_or(TablatureError::InvalidStringIndex {
                string_index,
                string_count: self.open_pitches.len(),
            })
    }

    pub fn effective_pitch(&self, string_index: usize, abs_fret: u8) -> TabResult<u8> {
        if abs_fret > self.max_frets {
            return Err(TablatureError::InvalidFretRange {
                min_fret: abs_fret,
                max_fret: self.max_frets,
            });
        }
        let base = self.open_pitch(string_index)?;
        let pitch_u16 = u16::from(base) + u16::from(abs_fret);
        if pitch_u16 > 127 {
            return Err(TablatureError::InvalidMidiPitch { pitch: 127 });
        }
        Ok(pitch_u16 as u8)
    }

    pub fn midi_range(&self) -> TabResult<(u8, u8)> {
        self.validate()?;
        let mut min_pitch = 127u8;
        let mut max_pitch = 0u8;
        for &open in &self.open_pitches {
            if open < min_pitch {
                min_pitch = open;
            }
            let top = open.saturating_add(self.max_frets);
            if top > max_pitch {
                max_pitch = top;
            }
        }
        Ok((min_pitch, max_pitch))
    }

    pub fn apply_semitone_shift(&self, delta: i8) -> TabResult<Self> {
        let mut shifted = Vec::with_capacity(self.open_pitches.len());
        for &pitch in &self.open_pitches {
            let next = i16::from(pitch) + i16::from(delta);
            if !(0..=127).contains(&next) {
                return Err(TablatureError::InvalidMidiPitch { pitch });
            }
            shifted.push(next as u8);
        }
        let next_spec = Self {
            id: self.id.clone(),
            name: self.name.clone(),
            instrument: self.instrument,
            preset: TuningPresetKind::Custom,
            open_pitches: shifted,
            max_frets: self.max_frets,
        };
        next_spec.validate()?;
        Ok(next_spec)
    }

    pub fn with_string_offset(&self, string_index: usize, delta: i8) -> TabResult<Self> {
        let base = self.open_pitch(string_index)?;
        let next = i16::from(base) + i16::from(delta);
        if !(0..=127).contains(&next) {
            return Err(TablatureError::InvalidMidiPitch { pitch: base });
        }
        let mut pitches = self.open_pitches.clone();
        if let Some(slot) = pitches.get_mut(string_index) {
            *slot = next as u8;
        }
        let next_spec = Self {
            id: self.id.clone(),
            name: self.name.clone(),
            instrument: self.instrument,
            preset: TuningPresetKind::Custom,
            open_pitches: pitches,
            max_frets: self.max_frets,
        };
        next_spec.validate()?;
        Ok(next_spec)
    }
}

pub fn pitch_class_label(midi_pitch: u8) -> &'static str {
    match midi_pitch % 12 {
        0 => "C",
        1 => "C#",
        2 => "D",
        3 => "D#",
        4 => "E",
        5 => "F",
        6 => "F#",
        7 => "G",
        8 => "G#",
        9 => "A",
        10 => "A#",
        _ => "B",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CapoMode {
    None,
    Full {
        fret: u8,
    },
    Partial {
        fret: u8,
        covered_strings: BTreeSet<usize>,
    },
    DropCapo {
        base_fret: u8,
        uncapoed_strings: BTreeSet<usize>,
    },
    PerString(BTreeMap<usize, u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapoConfig {
    pub mode: CapoMode,
}

impl CapoConfig {
    pub fn none() -> Self {
        Self {
            mode: CapoMode::None,
        }
    }

    pub fn full(fret: u8) -> Self {
        Self {
            mode: CapoMode::Full { fret },
        }
    }

    pub fn partial(fret: u8, covered_strings: BTreeSet<usize>) -> Self {
        Self {
            mode: CapoMode::Partial {
                fret,
                covered_strings,
            },
        }
    }

    pub fn drop_capo(base_fret: u8, uncapoed_strings: BTreeSet<usize>) -> Self {
        Self {
            mode: CapoMode::DropCapo {
                base_fret,
                uncapoed_strings,
            },
        }
    }

    pub fn per_string(map: BTreeMap<usize, u8>) -> Self {
        Self {
            mode: CapoMode::PerString(map),
        }
    }

    pub fn validate(&self, tuning: &TuningSpec) -> TabResult<()> {
        tuning.validate()?;
        let count = tuning.string_count();
        let max_frets = tuning.max_frets;
        match &self.mode {
            CapoMode::None => Ok(()),
            CapoMode::Full { fret } => {
                if *fret >= max_frets {
                    return Err(TablatureError::InvalidCapo {
                        capo_fret: *fret,
                        max_frets,
                    });
                }
                Ok(())
            }
            CapoMode::Partial {
                fret,
                covered_strings,
            } => {
                if *fret >= max_frets {
                    return Err(TablatureError::InvalidCapo {
                        capo_fret: *fret,
                        max_frets,
                    });
                }
                for &idx in covered_strings {
                    if idx >= count {
                        return Err(TablatureError::InvalidPartialCapoMask {
                            string_index: idx,
                            string_count: count,
                        });
                    }
                }
                Ok(())
            }
            CapoMode::DropCapo {
                base_fret,
                uncapoed_strings,
            } => {
                if *base_fret >= max_frets {
                    return Err(TablatureError::InvalidCapo {
                        capo_fret: *base_fret,
                        max_frets,
                    });
                }
                for &idx in uncapoed_strings {
                    if idx >= count {
                        return Err(TablatureError::InvalidPartialCapoMask {
                            string_index: idx,
                            string_count: count,
                        });
                    }
                }
                Ok(())
            }
            CapoMode::PerString(map) => {
                for (&idx, &fret) in map {
                    if idx >= count {
                        return Err(TablatureError::InvalidPartialCapoMask {
                            string_index: idx,
                            string_count: count,
                        });
                    }
                    if fret >= max_frets {
                        return Err(TablatureError::InvalidCapo {
                            capo_fret: fret,
                            max_frets,
                        });
                    }
                }
                Ok(())
            }
        }
    }

    pub fn capo_fret_for_string(&self, string_index: usize) -> u8 {
        match &self.mode {
            CapoMode::None => 0,
            CapoMode::Full { fret } => *fret,
            CapoMode::Partial {
                fret,
                covered_strings,
            } => {
                if covered_strings.contains(&string_index) {
                    *fret
                } else {
                    0
                }
            }
            CapoMode::DropCapo {
                base_fret,
                uncapoed_strings,
            } => {
                if uncapoed_strings.contains(&string_index) {
                    0
                } else {
                    *base_fret
                }
            }
            CapoMode::PerString(map) => map.get(&string_index).copied().unwrap_or(0),
        }
    }

    pub fn sounding_open_pitch(&self, tuning: &TuningSpec, string_index: usize) -> TabResult<u8> {
        let capo_fret = self.capo_fret_for_string(string_index);
        tuning.effective_pitch(string_index, capo_fret)
    }

    pub fn abs_to_rel_fret(&self, string_index: usize, abs_fret: u8) -> TabResult<u8> {
        let capo_fret = self.capo_fret_for_string(string_index);
        if abs_fret < capo_fret {
            return Err(TablatureError::FretBelowCapo {
                string_index,
                abs_fret,
                capo_fret,
            });
        }
        Ok(abs_fret - capo_fret)
    }

    pub fn rel_to_abs_fret(
        &self,
        tuning: &TuningSpec,
        string_index: usize,
        rel_fret: u8,
    ) -> TabResult<u8> {
        let capo_fret = self.capo_fret_for_string(string_index);
        let abs = capo_fret.saturating_add(rel_fret);
        if abs > tuning.max_frets {
            return Err(TablatureError::InvalidFretRange {
                min_fret: abs,
                max_fret: tuning.max_frets,
            });
        }
        Ok(abs)
    }

    pub fn transpose_to_sounding(
        &self,
        tuning: &TuningSpec,
        string_index: usize,
        rel_fret: u8,
    ) -> TabResult<u8> {
        let abs = self.rel_to_abs_fret(tuning, string_index, rel_fret)?;
        tuning.effective_pitch(string_index, abs)
    }

    pub fn effective_midi_range(&self, tuning: &TuningSpec) -> TabResult<(u8, u8)> {
        self.validate(tuning)?;
        let mut min_pitch = 127u8;
        let mut max_pitch = 0u8;
        for string_index in 0..tuning.string_count() {
            let low = self.sounding_open_pitch(tuning, string_index)?;
            let high = tuning.effective_pitch(string_index, tuning.max_frets)?;
            if low < min_pitch {
                min_pitch = low;
            }
            if high > max_pitch {
                max_pitch = high;
            }
        }
        Ok((min_pitch, max_pitch))
    }

    pub fn candidates_for_pitch(
        &self,
        tuning: &TuningSpec,
        midi_pitch: u8,
        min_abs_fret: u8,
        max_abs_fret: u8,
        allow_open_strings: bool,
    ) -> Vec<FretPosition> {
        let mut out = Vec::new();
        let upper = max_abs_fret.min(tuning.max_frets);
        for string_index in 0..tuning.string_count() {
            let capo_fret = self.capo_fret_for_string(string_index);
            let open_pitch = match tuning.open_pitch(string_index) {
                Ok(v) => v,
                Err(_) => continue,
            };
            if midi_pitch < open_pitch {
                continue;
            }
            let abs_diff = midi_pitch - open_pitch;
            if abs_diff < capo_fret || abs_diff > upper {
                continue;
            }
            let is_open = abs_diff == capo_fret;
            if is_open && !allow_open_strings {
                continue;
            }
            if !is_open && abs_diff < min_abs_fret {
                continue;
            }
            out.push(FretPosition {
                string_index,
                abs_fret: abs_diff,
                rel_fret: abs_diff - capo_fret,
                midi_pitch,
                is_open,
            });
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct FretPosition {
    pub string_index: usize,
    pub abs_fret: u8,
    pub rel_fret: u8,
    pub midi_pitch: u8,
    pub is_open: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FingerNumber {
    Open,
    Index,
    Middle,
    Ring,
    Pinky,
    Thumb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlayTechnique {
    Normal,
    HammerOn,
    PullOff,
    SlideUp,
    SlideDown,
    Bend,
    Vibrato,
    HarmonicNatural,
    HarmonicArtificial,
    PalmMute,
    Tap,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordNoteInput {
    pub midi_pitch: u8,
    pub technique: PlayTechnique,
    pub preferred_string: Option<usize>,
    pub locked_fret: Option<u8>,
}

impl ChordNoteInput {
    pub fn plain(midi_pitch: u8) -> Self {
        Self {
            midi_pitch,
            technique: PlayTechnique::Normal,
            preferred_string: None,
            locked_fret: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteEventInput {
    pub tick: u64,
    pub duration_ticks: u64,
    pub notes: Vec<ChordNoteInput>,
}

impl NoteEventInput {
    pub fn single(tick: u64, duration_ticks: u64, midi_pitch: u8) -> Self {
        Self {
            tick,
            duration_ticks,
            notes: vec![ChordNoteInput::plain(midi_pitch)],
        }
    }

    pub fn chord(tick: u64, duration_ticks: u64, pitches: &[u8]) -> Self {
        let mut notes = Vec::with_capacity(pitches.len());
        for &p in pitches {
            notes.push(ChordNoteInput::plain(p));
        }
        Self {
            tick,
            duration_ticks,
            notes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabNote {
    pub position: FretPosition,
    pub finger: FingerNumber,
    pub technique: PlayTechnique,
    pub is_barre: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TabEvent {
    pub tick: u64,
    pub duration_ticks: u64,
    pub notes: Vec<TabNote>,
    pub position_anchor: u8,
    pub barre_fret: Option<u8>,
    pub hand_span: u8,
    pub transition_cost: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolverWeights {
    pub span_weight: f64,
    pub shift_weight: f64,
    pub open_string_bonus: f64,
    pub high_fret_weight: f64,
    pub string_crossing_weight: f64,
    pub barre_penalty: f64,
    pub low_position_bias: f64,
    pub stretch_penalty: f64,
}

impl SolverWeights {
    pub fn balanced() -> Self {
        Self {
            span_weight: 2.2,
            shift_weight: 1.8,
            open_string_bonus: 3.0,
            high_fret_weight: 0.25,
            string_crossing_weight: 0.35,
            barre_penalty: 2.4,
            low_position_bias: 0.4,
            stretch_penalty: 3.5,
        }
    }

    pub fn validate(&self) -> TabResult<()> {
        let checks = [
            ("span_weight", self.span_weight),
            ("shift_weight", self.shift_weight),
            ("open_string_bonus", self.open_string_bonus),
            ("high_fret_weight", self.high_fret_weight),
            ("string_crossing_weight", self.string_crossing_weight),
            ("barre_penalty", self.barre_penalty),
            ("low_position_bias", self.low_position_bias),
            ("stretch_penalty", self.stretch_penalty),
        ];
        for (name, val) in checks {
            if !val.is_finite() || val < 0.0 {
                return Err(TablatureError::InvalidWeight {
                    name: String::from(name),
                    value: format!("{val}"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolverConfig {
    pub max_hand_span: u8,
    pub allow_barre: bool,
    pub allow_open_strings: bool,
    pub min_abs_fret: u8,
    pub max_abs_fret: u8,
    pub prefer_low_positions: bool,
    pub max_voicing_candidates: usize,
    pub weights: SolverWeights,
}

impl SolverConfig {
    pub fn guitar_balanced() -> Self {
        Self {
            max_hand_span: 4,
            allow_barre: true,
            allow_open_strings: true,
            min_abs_fret: 0,
            max_abs_fret: 22,
            prefer_low_positions: true,
            max_voicing_candidates: 64,
            weights: SolverWeights::balanced(),
        }
    }

    pub fn bass_compact() -> Self {
        let mut weights = SolverWeights::balanced();
        weights.span_weight = 2.8;
        weights.shift_weight = 2.0;
        weights.barre_penalty = 4.5;
        Self {
            max_hand_span: 3,
            allow_barre: false,
            allow_open_strings: true,
            min_abs_fret: 0,
            max_abs_fret: 20,
            prefer_low_positions: true,
            max_voicing_candidates: 48,
            weights,
        }
    }

    pub fn lead_upper_neck() -> Self {
        let mut weights = SolverWeights::balanced();
        weights.low_position_bias = 0.0;
        weights.open_string_bonus = 0.5;
        weights.high_fret_weight = 0.05;
        Self {
            max_hand_span: 5,
            allow_barre: true,
            allow_open_strings: false,
            min_abs_fret: 5,
            max_abs_fret: 24,
            prefer_low_positions: false,
            max_voicing_candidates: 64,
            weights,
        }
    }

    pub fn validate(&self, tuning: &TuningSpec) -> TabResult<()> {
        if self.max_hand_span == 0 || self.max_hand_span > 8 {
            return Err(TablatureError::InvalidHandSpan {
                span: self.max_hand_span,
            });
        }
        if self.min_abs_fret > self.max_abs_fret || self.max_abs_fret > tuning.max_frets {
            return Err(TablatureError::InvalidFretRange {
                min_fret: self.min_abs_fret,
                max_fret: self.max_abs_fret,
            });
        }
        self.weights.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SolvedTabScore {
    pub tuning: TuningSpec,
    pub capo: CapoConfig,
    pub events: Vec<TabEvent>,
    pub total_cost: f64,
    pub max_span_used: u8,
    pub total_position_shifts: u32,
    pub open_note_count: usize,
    pub barre_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CapoScoreSummary {
    pub capo_fret: u8,
    pub total_cost: f64,
    pub open_note_count: usize,
    pub max_span_used: u8,
    pub barre_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabAuditReport {
    pub is_valid: bool,
    pub diagnostics: Vec<String>,
    pub max_span_observed: u8,
    pub event_count: usize,
    pub note_count: usize,
}

#[derive(Debug, Clone)]
struct CandidateVoicing {
    notes: Vec<TabNote>,
    position_anchor: u8,
    barre_fret: Option<u8>,
    hand_span: u8,
    static_cost: f64,
}

pub struct FingeringSolver;

impl FingeringSolver {
    pub fn solve(
        tuning: &TuningSpec,
        capo: &CapoConfig,
        events: &[NoteEventInput],
        config: &SolverConfig,
    ) -> TabResult<SolvedTabScore> {
        tuning.validate()?;
        capo.validate(tuning)?;
        config.validate(tuning)?;
        if events.is_empty() {
            return Err(TablatureError::EmptySequence);
        }

        let (min_pitch, max_pitch) = capo.effective_midi_range(tuning)?;
        let mut layers: Vec<Vec<CandidateVoicing>> = Vec::with_capacity(events.len());

        for event in events {
            if event.notes.is_empty() {
                return Err(TablatureError::EmptyNoteList { tick: event.tick });
            }
            for note in &event.notes {
                if note.midi_pitch > 127 {
                    return Err(TablatureError::InvalidMidiPitch {
                        pitch: note.midi_pitch,
                    });
                }
                if note.midi_pitch < min_pitch || note.midi_pitch > max_pitch {
                    return Err(TablatureError::OutOfRangeNote {
                        midi_pitch: note.midi_pitch,
                        min_pitch,
                        max_pitch,
                    });
                }
            }
            let candidates = build_voicing_candidates(tuning, capo, event, config)?;
            if candidates.is_empty() {
                return Err(TablatureError::UnplayableEvent {
                    tick: event.tick,
                    reason: String::from("没有满足跨度、变调夹与弦位约束的组合指法"),
                });
            }
            layers.push(candidates);
        }

        let mut dp_cost: Vec<Vec<f64>> = Vec::with_capacity(layers.len());
        let mut dp_prev: Vec<Vec<usize>> = Vec::with_capacity(layers.len());

        let first_costs: Vec<f64> = layers[0].iter().map(|c| c.static_cost).collect();
        let first_prev: Vec<usize> = vec![0; layers[0].len()];
        dp_cost.push(first_costs);
        dp_prev.push(first_prev);

        for layer_idx in 1..layers.len() {
            let prev_layer = &layers[layer_idx - 1];
            let curr_layer = &layers[layer_idx];
            let prev_costs = &dp_cost[layer_idx - 1];
            let mut cur_costs = Vec::with_capacity(curr_layer.len());
            let mut cur_prev = Vec::with_capacity(curr_layer.len());

            for curr in curr_layer {
                let mut best_total = f64::INFINITY;
                let mut best_idx = 0usize;
                for (p_idx, prev) in prev_layer.iter().enumerate() {
                    let trans = transition_cost(prev, curr, &config.weights);
                    let total = prev_costs[p_idx] + trans + curr.static_cost;
                    if total < best_total {
                        best_total = total;
                        best_idx = p_idx;
                    }
                }
                cur_costs.push(best_total);
                cur_prev.push(best_idx);
            }
            dp_cost.push(cur_costs);
            dp_prev.push(cur_prev);
        }

        let last_idx = layers.len() - 1;
        let mut best_last = 0usize;
        let mut min_final = f64::INFINITY;
        for (idx, &cost) in dp_cost[last_idx].iter().enumerate() {
            if cost < min_final {
                min_final = cost;
                best_last = idx;
            }
        }

        let mut chosen_indices = vec![0usize; layers.len()];
        let mut cursor = best_last;
        for layer_idx in (0..layers.len()).rev() {
            chosen_indices[layer_idx] = cursor;
            if layer_idx > 0 {
                cursor = dp_prev[layer_idx][cursor];
            }
        }

        let mut solved_events = Vec::with_capacity(layers.len());
        let mut max_span_used = 0u8;
        let mut total_position_shifts = 0u32;
        let mut open_note_count = 0usize;
        let mut barre_count = 0usize;
        let mut prev_anchor: Option<u8> = None;

        for (idx, event) in events.iter().enumerate() {
            let chosen = &layers[idx][chosen_indices[idx]];
            let trans = if idx == 0 {
                0.0
            } else {
                let prev = &layers[idx - 1][chosen_indices[idx - 1]];
                transition_cost(prev, chosen, &config.weights)
            };
            if chosen.hand_span > max_span_used {
                max_span_used = chosen.hand_span;
            }
            if chosen.barre_fret.is_some() {
                barre_count += 1;
            }
            for note in &chosen.notes {
                if note.position.is_open {
                    open_note_count += 1;
                }
            }
            if let Some(pa) = prev_anchor {
                let diff = chosen.position_anchor.abs_diff(pa);
                if diff > 0 {
                    total_position_shifts += u32::from(diff);
                }
            }
            prev_anchor = Some(chosen.position_anchor);
            solved_events.push(TabEvent {
                tick: event.tick,
                duration_ticks: event.duration_ticks,
                notes: chosen.notes.clone(),
                position_anchor: chosen.position_anchor,
                barre_fret: chosen.barre_fret,
                hand_span: chosen.hand_span,
                transition_cost: trans,
            });
        }

        Ok(SolvedTabScore {
            tuning: tuning.clone(),
            capo: capo.clone(),
            events: solved_events,
            total_cost: min_final,
            max_span_used,
            total_position_shifts,
            open_note_count,
            barre_count,
        })
    }

    pub fn recommend_full_capo(
        tuning: &TuningSpec,
        events: &[NoteEventInput],
        config: &SolverConfig,
        max_capo_fret: u8,
    ) -> TabResult<Vec<CapoScoreSummary>> {
        tuning.validate()?;
        let limit = max_capo_fret.min(tuning.max_frets.saturating_sub(1));
        let mut summaries = Vec::new();
        for capo_fret in 0..=limit {
            let capo = if capo_fret == 0 {
                CapoConfig::none()
            } else {
                CapoConfig::full(capo_fret)
            };
            let mut local_cfg = config.clone();
            if local_cfg.max_abs_fret < capo_fret {
                continue;
            }
            if local_cfg.min_abs_fret < capo_fret {
                local_cfg.min_abs_fret = capo_fret;
            }
            if let Ok(solved) = Self::solve(tuning, &capo, events, &local_cfg) {
                summaries.push(CapoScoreSummary {
                    capo_fret,
                    total_cost: solved.total_cost,
                    open_note_count: solved.open_note_count,
                    max_span_used: solved.max_span_used,
                    barre_count: solved.barre_count,
                });
            }
        }
        summaries.sort_by(|a, b| {
            a.total_cost
                .total_cmp(&b.total_cost)
                .then_with(|| b.open_note_count.cmp(&a.open_note_count))
                .then_with(|| a.capo_fret.cmp(&b.capo_fret))
        });
        Ok(summaries)
    }

    pub fn remap_score(
        source: &SolvedTabScore,
        target_tuning: &TuningSpec,
        target_capo: &CapoConfig,
        config: &SolverConfig,
    ) -> TabResult<SolvedTabScore> {
        let mut inputs = Vec::with_capacity(source.events.len());
        for ev in &source.events {
            let mut notes = Vec::with_capacity(ev.notes.len());
            for n in &ev.notes {
                notes.push(ChordNoteInput {
                    midi_pitch: n.position.midi_pitch,
                    technique: n.technique,
                    preferred_string: None,
                    locked_fret: None,
                });
            }
            inputs.push(NoteEventInput {
                tick: ev.tick,
                duration_ticks: ev.duration_ticks,
                notes,
            });
        }
        Self::solve(target_tuning, target_capo, &inputs, config)
    }
}

fn build_voicing_candidates(
    tuning: &TuningSpec,
    capo: &CapoConfig,
    event: &NoteEventInput,
    config: &SolverConfig,
) -> TabResult<Vec<CandidateVoicing>> {
    if event.notes.len() > tuning.string_count() {
        return Err(TablatureError::UnplayableEvent {
            tick: event.tick,
            reason: String::from("和弦音符数量超过乐器琴弦总数"),
        });
    }

    let mut per_note_options: Vec<Vec<(FretPosition, PlayTechnique)>> =
        Vec::with_capacity(event.notes.len());
    for note in &event.notes {
        let mut cands = capo.candidates_for_pitch(
            tuning,
            note.midi_pitch,
            config.min_abs_fret,
            config.max_abs_fret,
            config.allow_open_strings,
        );
        if let Some(pref_str) = note.preferred_string {
            if pref_str >= tuning.string_count() {
                return Err(TablatureError::InvalidStringIndex {
                    string_index: pref_str,
                    string_count: tuning.string_count(),
                });
            }
            cands.retain(|p| p.string_index == pref_str);
        }
        if let Some(locked_abs) = note.locked_fret {
            cands.retain(|p| p.abs_fret == locked_abs);
        }
        if cands.is_empty() {
            return Err(TablatureError::UnplayableEvent {
                tick: event.tick,
                reason: format!("音高 {} 在当前约束下没有可用弦品", note.midi_pitch),
            });
        }
        let mapped: Vec<(FretPosition, PlayTechnique)> =
            cands.into_iter().map(|p| (p, note.technique)).collect();
        per_note_options.push(mapped);
    }

    let mut raw_combos: Vec<Vec<(FretPosition, PlayTechnique)>> = Vec::new();
    let mut current: Vec<(FretPosition, PlayTechnique)> = Vec::with_capacity(event.notes.len());
    let mut used_strings = BTreeSet::new();
    collect_combos(
        &per_note_options,
        0,
        &mut used_strings,
        &mut current,
        &mut raw_combos,
        config.max_hand_span,
        config.max_voicing_candidates.saturating_mul(4).max(64),
    );

    if raw_combos.is_empty() {
        return Err(TablatureError::ConflictingChordFrets {
            tick: event.tick,
            string_index: 0,
        });
    }

    let mut voicings = Vec::with_capacity(raw_combos.len());
    for combo in raw_combos {
        if let Some(voicing) = evaluate_voicing(combo, config) {
            voicings.push(voicing);
        }
    }
    voicings.sort_by(|a, b| a.static_cost.total_cmp(&b.static_cost));
    if voicings.len() > config.max_voicing_candidates {
        voicings.truncate(config.max_voicing_candidates);
    }
    Ok(voicings)
}

fn collect_combos(
    options: &[Vec<(FretPosition, PlayTechnique)>],
    depth: usize,
    used_strings: &mut BTreeSet<usize>,
    current: &mut Vec<(FretPosition, PlayTechnique)>,
    out: &mut Vec<Vec<(FretPosition, PlayTechnique)>>,
    max_span: u8,
    limit: usize,
) {
    if out.len() >= limit {
        return;
    }
    if depth == options.len() {
        out.push(current.clone());
        return;
    }
    for &(pos, tech) in &options[depth] {
        if used_strings.contains(&pos.string_index) {
            continue;
        }
        if !pos.is_open {
            let mut min_f = pos.abs_fret;
            let mut max_f = pos.abs_fret;
            for &(prev_pos, _) in current.iter() {
                if !prev_pos.is_open {
                    if prev_pos.abs_fret < min_f {
                        min_f = prev_pos.abs_fret;
                    }
                    if prev_pos.abs_fret > max_f {
                        max_f = prev_pos.abs_fret;
                    }
                }
            }
            if max_f.saturating_sub(min_f) > max_span {
                continue;
            }
        }
        used_strings.insert(pos.string_index);
        current.push((pos, tech));
        collect_combos(
            options,
            depth + 1,
            used_strings,
            current,
            out,
            max_span,
            limit,
        );
        current.pop();
        used_strings.remove(&pos.string_index);
        if out.len() >= limit {
            return;
        }
    }
}

fn evaluate_voicing(
    mut combo: Vec<(FretPosition, PlayTechnique)>,
    config: &SolverConfig,
) -> Option<CandidateVoicing> {
    combo.sort_by_key(|(pos, _)| pos.string_index);
    let mut fretted_abs: Vec<u8> = Vec::new();
    let mut open_count = 0usize;
    let mut fret_counts: BTreeMap<u8, usize> = BTreeMap::new();

    for &(pos, _) in &combo {
        if pos.is_open {
            open_count += 1;
        } else {
            fretted_abs.push(pos.abs_fret);
            *fret_counts.entry(pos.abs_fret).or_insert(0) += 1;
        }
    }

    let (min_fret, max_fret, hand_span, position_anchor) = if fretted_abs.is_empty() {
        (0u8, 0u8, 0u8, 0u8)
    } else {
        let mut lo = u8::MAX;
        let mut hi = 0u8;
        for &f in &fretted_abs {
            if f < lo {
                lo = f;
            }
            if f > hi {
                hi = f;
            }
        }
        (lo, hi, hi.saturating_sub(lo), lo)
    };

    if hand_span > config.max_hand_span {
        return None;
    }

    let min_fret_count = fret_counts.get(&min_fret).copied().unwrap_or(0);
    let barre_fret = if !fretted_abs.is_empty()
        && ((fretted_abs.len() >= 5 && min_fret_count >= 2)
            || (min_fret_count >= 3 && max_fret > min_fret))
    {
        Some(min_fret)
    } else {
        None
    };

    if barre_fret.is_some() && !config.allow_barre {
        return None;
    }

    let mut notes = Vec::with_capacity(combo.len());
    for (pos, technique) in combo {
        let (finger, is_barre) = assign_finger(&pos, min_fret, barre_fret);
        notes.push(TabNote {
            position: pos,
            finger,
            technique,
            is_barre,
        });
    }

    let w = &config.weights;
    let mut cost = f64::from(hand_span) * w.span_weight;
    if hand_span >= 4 {
        cost += f64::from(hand_span - 3) * w.stretch_penalty;
    }
    cost -= (open_count as f64) * w.open_string_bonus;
    if barre_fret.is_some() {
        cost += w.barre_penalty;
    }
    if config.prefer_low_positions {
        cost += f64::from(position_anchor) * w.low_position_bias;
    }
    for n in &notes {
        if !n.position.is_open {
            cost += f64::from(n.position.abs_fret) * w.high_fret_weight;
        }
    }

    Some(CandidateVoicing {
        notes,
        position_anchor,
        barre_fret,
        hand_span,
        static_cost: cost,
    })
}

fn assign_finger(pos: &FretPosition, min_fret: u8, barre_fret: Option<u8>) -> (FingerNumber, bool) {
    if pos.is_open {
        return (FingerNumber::Open, false);
    }
    if let Some(bf) = barre_fret
        && pos.abs_fret == bf
    {
        return (FingerNumber::Index, true);
    }
    let offset = pos.abs_fret.saturating_sub(min_fret);
    let finger = match offset {
        0 => FingerNumber::Index,
        1 => FingerNumber::Middle,
        2 => FingerNumber::Ring,
        3..=4 => FingerNumber::Pinky,
        _ => FingerNumber::Thumb,
    };
    (finger, false)
}

fn transition_cost(prev: &CandidateVoicing, curr: &CandidateVoicing, w: &SolverWeights) -> f64 {
    let shift = f64::from(curr.position_anchor.abs_diff(prev.position_anchor));
    let mut cost = shift * w.shift_weight;
    if let (Some(pn), Some(cn)) = (prev.notes.first(), curr.notes.first()) {
        let string_diff = pn.position.string_index.abs_diff(cn.position.string_index);
        cost += (string_diff as f64) * w.string_crossing_weight;
    }
    cost
}

pub fn render_ascii_tablature(score: &SolvedTabScore, events_per_measure: usize) -> String {
    let step = events_per_measure.max(1);
    let string_count = score.tuning.string_count();
    let mut lines: Vec<String> = Vec::with_capacity(string_count + 1);
    let header = match &score.capo.mode {
        CapoMode::None => format!("调弦: {} | 变调夹: 无", score.tuning.name),
        CapoMode::Full { fret } => format!("调弦: {} | 变调夹: 第 {fret} 品", score.tuning.name),
        CapoMode::Partial { fret, .. } => {
            format!("调弦: {} | 变调夹: 局部第 {fret} 品", score.tuning.name)
        }
        CapoMode::DropCapo { base_fret, .. } => {
            format!(
                "调弦: {} | 变调夹: Drop 第 {base_fret} 品",
                score.tuning.name
            )
        }
        CapoMode::PerString(_) => format!("调弦: {} | 变调夹: 逐弦自定义", score.tuning.name),
    };
    lines.push(header);

    for rev_idx in (0..string_count).rev() {
        let label = score
            .tuning
            .open_pitch(rev_idx)
            .map(pitch_class_label)
            .unwrap_or("?");
        let mut line = format!("{label:<2}|");
        for (ev_idx, ev) in score.events.iter().enumerate() {
            let mut token = String::from("---");
            for note in &ev.notes {
                if note.position.string_index == rev_idx {
                    token = format!("{:<3}", note.position.rel_fret).replace(' ', "-");
                    break;
                }
            }
            line.push_str(&token);
            if (ev_idx + 1) % step == 0 || ev_idx + 1 == score.events.len() {
                line.push('|');
            }
        }
        lines.push(line);
    }
    lines.join("\n")
}

pub fn compute_score_checksum(score: &SolvedTabScore) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    let prime: u64 = 0x100000001b3;
    let mut feed = |bytes: &[u8]| {
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(prime);
        }
    };
    feed(score.tuning.id.as_bytes());
    feed(&score.tuning.open_pitches);
    feed(&[score.tuning.max_frets]);
    for string_idx in 0..score.tuning.string_count() {
        feed(&[score.capo.capo_fret_for_string(string_idx)]);
    }
    for ev in &score.events {
        feed(&ev.tick.to_le_bytes());
        feed(&ev.duration_ticks.to_le_bytes());
        feed(&[ev.position_anchor, ev.hand_span]);
        for n in &ev.notes {
            feed(&[
                n.position.string_index as u8,
                n.position.abs_fret,
                n.position.rel_fret,
                n.position.midi_pitch,
            ]);
        }
    }
    hash
}

pub fn audit_score(score: &SolvedTabScore, max_allowed_span: u8) -> TabAuditReport {
    let mut diagnostics = Vec::new();
    let mut max_span_observed = 0u8;
    let mut note_count = 0usize;

    if let Err(err) = score.tuning.validate() {
        diagnostics.push(err.to_string());
    }
    if let Err(err) = score.capo.validate(&score.tuning) {
        diagnostics.push(err.to_string());
    }

    for ev in &score.events {
        let mut seen_strings = BTreeSet::new();
        let mut min_f = u8::MAX;
        let mut max_f = 0u8;
        let mut has_fretted = false;

        for n in &ev.notes {
            note_count += 1;
            let s = n.position.string_index;
            if !seen_strings.insert(s) {
                diagnostics.push(
                    TablatureError::ConflictingChordFrets {
                        tick: ev.tick,
                        string_index: s,
                    }
                    .to_string(),
                );
            }
            let capo_fret = score.capo.capo_fret_for_string(s);
            if n.position.abs_fret < capo_fret {
                diagnostics.push(
                    TablatureError::FretBelowCapo {
                        string_index: s,
                        abs_fret: n.position.abs_fret,
                        capo_fret,
                    }
                    .to_string(),
                );
            }
            match score.tuning.effective_pitch(s, n.position.abs_fret) {
                Ok(actual) => {
                    if actual != n.position.midi_pitch {
                        diagnostics.push(
                            TablatureError::PitchMismatch {
                                tick: ev.tick,
                                expected: n.position.midi_pitch,
                                actual,
                            }
                            .to_string(),
                        );
                    }
                }
                Err(err) => diagnostics.push(err.to_string()),
            }
            if !n.position.is_open {
                has_fretted = true;
                if n.position.abs_fret < min_f {
                    min_f = n.position.abs_fret;
                }
                if n.position.abs_fret > max_f {
                    max_f = n.position.abs_fret;
                }
            }
        }
        let span = if has_fretted {
            max_f.saturating_sub(min_f)
        } else {
            0
        };
        if span > max_span_observed {
            max_span_observed = span;
        }
        if span > max_allowed_span {
            diagnostics.push(
                TablatureError::SpanExceeded {
                    tick: ev.tick,
                    actual: span,
                    limit: max_allowed_span,
                }
                .to_string(),
            );
        }
    }

    TabAuditReport {
        is_valid: diagnostics.is_empty(),
        diagnostics,
        max_span_observed,
        event_count: score.events.len(),
        note_count,
    }
}

#[cfg(test)]
mod tests;
