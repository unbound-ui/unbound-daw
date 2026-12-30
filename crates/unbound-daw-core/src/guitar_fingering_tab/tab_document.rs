use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::GuitarFingeringTabError;

pub const MIN_GUITAR_STRINGS: usize = 4;
pub const MAX_GUITAR_STRINGS: usize = 8;
pub const MAX_GUITAR_FRETS: u8 = 24;
pub const MAX_CAPO_FRET: u8 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum InstrumentStringKind {
    GuitarSix,
    GuitarSeven,
    GuitarEight,
    BassFour,
    BassFive,
    BassSix,
}

impl InstrumentStringKind {
    pub fn expected_string_count(self) -> usize {
        match self {
            Self::GuitarSix | Self::BassSix => 6,
            Self::GuitarSeven => 7,
            Self::GuitarEight => 8,
            Self::BassFour => 4,
            Self::BassFive => 5,
        }
    }

    pub fn as_code(self) -> &'static str {
        match self {
            Self::GuitarSix => "guitar_6",
            Self::GuitarSeven => "guitar_7",
            Self::GuitarEight => "guitar_8",
            Self::BassFour => "bass_4",
            Self::BassFive => "bass_5",
            Self::BassSix => "bass_6",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "guitar_6" => Some(Self::GuitarSix),
            "guitar_7" => Some(Self::GuitarSeven),
            "guitar_8" => Some(Self::GuitarEight),
            "bass_4" => Some(Self::BassFour),
            "bass_5" => Some(Self::BassFive),
            "bass_6" => Some(Self::BassSix),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum GuitarTuningPreset {
    StandardSix,
    DropD,
    Dadgad,
    OpenG,
    OpenD,
    HalfStepDown,
    SevenStringStandard,
    SevenStringDropA,
    EightStringStandard,
    BassFourStandard,
    BassFiveStandard,
    BassSixStandard,
}

impl GuitarTuningPreset {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::StandardSix => "standard_6",
            Self::DropD => "drop_d",
            Self::Dadgad => "dadgad",
            Self::OpenG => "open_g",
            Self::OpenD => "open_d",
            Self::HalfStepDown => "half_step_down",
            Self::SevenStringStandard => "seven_standard",
            Self::SevenStringDropA => "seven_drop_a",
            Self::EightStringStandard => "eight_standard",
            Self::BassFourStandard => "bass_4_standard",
            Self::BassFiveStandard => "bass_5_standard",
            Self::BassSixStandard => "bass_6_standard",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "standard_6" => Some(Self::StandardSix),
            "drop_d" => Some(Self::DropD),
            "dadgad" => Some(Self::Dadgad),
            "open_g" => Some(Self::OpenG),
            "open_d" => Some(Self::OpenD),
            "half_step_down" => Some(Self::HalfStepDown),
            "seven_standard" => Some(Self::SevenStringStandard),
            "seven_drop_a" => Some(Self::SevenStringDropA),
            "eight_standard" => Some(Self::EightStringStandard),
            "bass_4_standard" => Some(Self::BassFourStandard),
            "bass_5_standard" => Some(Self::BassFiveStandard),
            "bass_6_standard" => Some(Self::BassSixStandard),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StringTuningProfile {
    pub kind: InstrumentStringKind,
    pub preset: Option<GuitarTuningPreset>,
    pub name_zh: String,
    pub open_midi_pitches: Vec<u8>,
    pub fret_count: u8,
    pub capo_fret: u8,
}

impl StringTuningProfile {
    pub fn from_preset(preset: GuitarTuningPreset) -> Self {
        match preset {
            GuitarTuningPreset::StandardSix => Self {
                kind: InstrumentStringKind::GuitarSix,
                preset: Some(preset),
                name_zh: "标准六弦".to_string(),
                open_midi_pitches: vec![40, 45, 50, 55, 59, 64],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::DropD => Self {
                kind: InstrumentStringKind::GuitarSix,
                preset: Some(preset),
                name_zh: "降 D 调弦".to_string(),
                open_midi_pitches: vec![38, 45, 50, 55, 59, 64],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::Dadgad => Self {
                kind: InstrumentStringKind::GuitarSix,
                preset: Some(preset),
                name_zh: "DADGAD 调弦".to_string(),
                open_midi_pitches: vec![38, 45, 50, 55, 57, 62],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::OpenG => Self {
                kind: InstrumentStringKind::GuitarSix,
                preset: Some(preset),
                name_zh: "开放 G 调弦".to_string(),
                open_midi_pitches: vec![38, 43, 50, 55, 59, 62],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::OpenD => Self {
                kind: InstrumentStringKind::GuitarSix,
                preset: Some(preset),
                name_zh: "开放 D 调弦".to_string(),
                open_midi_pitches: vec![38, 45, 50, 54, 57, 62],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::HalfStepDown => Self {
                kind: InstrumentStringKind::GuitarSix,
                preset: Some(preset),
                name_zh: "降半音六弦".to_string(),
                open_midi_pitches: vec![39, 44, 49, 54, 58, 63],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::SevenStringStandard => Self {
                kind: InstrumentStringKind::GuitarSeven,
                preset: Some(preset),
                name_zh: "七弦标准 B".to_string(),
                open_midi_pitches: vec![35, 40, 45, 50, 55, 59, 64],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::SevenStringDropA => Self {
                kind: InstrumentStringKind::GuitarSeven,
                preset: Some(preset),
                name_zh: "七弦降 A".to_string(),
                open_midi_pitches: vec![33, 40, 45, 50, 55, 59, 64],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::EightStringStandard => Self {
                kind: InstrumentStringKind::GuitarEight,
                preset: Some(preset),
                name_zh: "八弦标准升 F".to_string(),
                open_midi_pitches: vec![30, 35, 40, 45, 50, 55, 59, 64],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::BassFourStandard => Self {
                kind: InstrumentStringKind::BassFour,
                preset: Some(preset),
                name_zh: "四弦贝斯标准".to_string(),
                open_midi_pitches: vec![28, 33, 38, 43],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::BassFiveStandard => Self {
                kind: InstrumentStringKind::BassFive,
                preset: Some(preset),
                name_zh: "五弦贝斯标准".to_string(),
                open_midi_pitches: vec![23, 28, 33, 38, 43],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
            GuitarTuningPreset::BassSixStandard => Self {
                kind: InstrumentStringKind::BassSix,
                preset: Some(preset),
                name_zh: "六弦贝斯标准".to_string(),
                open_midi_pitches: vec![23, 28, 33, 38, 43, 48],
                fret_count: MAX_GUITAR_FRETS,
                capo_fret: 0,
            },
        }
    }

    pub fn with_capo(mut self, capo_fret: u8) -> Result<Self, GuitarFingeringTabError> {
        self.capo_fret = capo_fret;
        self.validate()?;
        Ok(self)
    }

    pub fn string_count(&self) -> usize {
        self.open_midi_pitches.len()
    }

    pub fn is_open_fret(&self, fret: u8) -> bool {
        fret == self.capo_fret
    }

    pub fn pitch_at(&self, pos: FretPosition) -> Option<u8> {
        let open = *self.open_midi_pitches.get(usize::from(pos.string_index))?;
        if pos.fret < self.capo_fret || pos.fret > self.fret_count {
            return None;
        }
        let pitch = open.checked_add(pos.fret)?;
        if pitch <= 127 { Some(pitch) } else { None }
    }

    pub fn positions_for_pitch(&self, midi_pitch: u8) -> Vec<FretPosition> {
        if midi_pitch > 127 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for (idx, &open) in self.open_midi_pitches.iter().enumerate() {
            if midi_pitch < open {
                continue;
            }
            let fret = midi_pitch - open;
            if fret >= self.capo_fret
                && fret <= self.fret_count
                && let Ok(string_index) = u8::try_from(idx)
            {
                out.push(FretPosition { string_index, fret });
            }
        }
        out
    }

    pub fn string_label(&self, string_index: usize) -> String {
        let Some(&open) = self.open_midi_pitches.get(string_index) else {
            return "?".to_string();
        };
        let pitch_class = open % 12;
        let is_top_string = string_index + 1 == self.open_midi_pitches.len();
        let name = match pitch_class {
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
        };
        if is_top_string && pitch_class == 4 && open >= 60 {
            "e".to_string()
        } else {
            name.to_string()
        }
    }

    pub fn validate(&self) -> Result<(), GuitarFingeringTabError> {
        let count = self.open_midi_pitches.len();
        if !(MIN_GUITAR_STRINGS..=MAX_GUITAR_STRINGS).contains(&count) {
            return Err(GuitarFingeringTabError::InvalidTuning {
                reason: format!(
                    "弦数 {count} 超出允许范围 {MIN_GUITAR_STRINGS}..={MAX_GUITAR_STRINGS}"
                ),
            });
        }
        if count != self.kind.expected_string_count() {
            return Err(GuitarFingeringTabError::InvalidTuning {
                reason: format!(
                    "乐器类型 {:?} 需要 {} 根弦，实际提供了 {} 根弦",
                    self.kind,
                    self.kind.expected_string_count(),
                    count
                ),
            });
        }
        if self.fret_count == 0 || self.fret_count > MAX_GUITAR_FRETS {
            return Err(GuitarFingeringTabError::InvalidTuning {
                reason: format!(
                    "品数 {} 超出允许范围 1..={MAX_GUITAR_FRETS}",
                    self.fret_count
                ),
            });
        }
        if self.capo_fret > MAX_CAPO_FRET || self.capo_fret >= self.fret_count {
            return Err(GuitarFingeringTabError::InvalidTuning {
                reason: format!(
                    "变调夹品位 {} 非法 (上限 {}, 总品数 {})",
                    self.capo_fret, MAX_CAPO_FRET, self.fret_count
                ),
            });
        }
        for (idx, &pitch) in self.open_midi_pitches.iter().enumerate() {
            if pitch > 127 {
                return Err(GuitarFingeringTabError::InvalidTuning {
                    reason: format!("第 {idx} 弦空弦音高 {pitch} 超出 MIDI 范围 0..=127"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FretPosition {
    pub string_index: u8,
    pub fret: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HarmonicKind {
    Natural,
    Artificial,
    Pinch,
}

impl HarmonicKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Natural => "natural",
            Self::Artificial => "artificial",
            Self::Pinch => "pinch",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "natural" => Some(Self::Natural),
            "artificial" => Some(Self::Artificial),
            "pinch" => Some(Self::Pinch),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SlideKind {
    LegatoUp,
    LegatoDown,
    ShiftUp,
    ShiftDown,
    IntoFromBelow,
    OutDownward,
}

impl SlideKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::LegatoUp => "legato_up",
            Self::LegatoDown => "legato_down",
            Self::ShiftUp => "shift_up",
            Self::ShiftDown => "shift_down",
            Self::IntoFromBelow => "into_from_below",
            Self::OutDownward => "out_downward",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "legato_up" => Some(Self::LegatoUp),
            "legato_down" => Some(Self::LegatoDown),
            "shift_up" => Some(Self::ShiftUp),
            "shift_down" => Some(Self::ShiftDown),
            "into_from_below" => Some(Self::IntoFromBelow),
            "out_downward" => Some(Self::OutDownward),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BendPoint {
    pub normalized_time: f32,
    pub semitone_offset: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GuitarTechnique {
    HammerOn,
    PullOff,
    Slide(SlideKind),
    Bend {
        points: Vec<BendPoint>,
        pre_bend: bool,
    },
    Vibrato {
        depth_cents: f32,
        rate_hz: f32,
    },
    PalmMute {
        depth: f32,
    },
    Harmonic {
        kind: HarmonicKind,
        touch_fret: u8,
    },
    Tap,
    LetRing,
}

impl GuitarTechnique {
    pub fn validate(&self, max_fret: u8) -> Result<(), GuitarFingeringTabError> {
        match self {
            Self::HammerOn | Self::PullOff | Self::Slide(_) | Self::Tap | Self::LetRing => Ok(()),
            Self::Bend { points, .. } => {
                if points.is_empty() {
                    return Err(GuitarFingeringTabError::InvalidTechnique {
                        reason: "推弦控制点列表不能为空".to_string(),
                    });
                }
                let mut prev_t = -1.0_f32;
                for pt in points {
                    if !pt.normalized_time.is_finite() || !pt.semitone_offset.is_finite() {
                        return Err(GuitarFingeringTabError::InvalidTechnique {
                            reason: "推弦控制点包含非有限浮点数".to_string(),
                        });
                    }
                    if !(0.0..=1.0).contains(&pt.normalized_time) {
                        return Err(GuitarFingeringTabError::InvalidTechnique {
                            reason: format!("推弦时间 {} 超出 0.0..=1.0", pt.normalized_time),
                        });
                    }
                    if pt.normalized_time < prev_t {
                        return Err(GuitarFingeringTabError::InvalidTechnique {
                            reason: "推弦控制点时间必须单调非递减".to_string(),
                        });
                    }
                    if !(-4.0..=6.0).contains(&pt.semitone_offset) {
                        return Err(GuitarFingeringTabError::InvalidTechnique {
                            reason: format!("推弦半音偏移 {} 超出 -4.0..=6.0", pt.semitone_offset),
                        });
                    }
                    prev_t = pt.normalized_time;
                }
                Ok(())
            }
            Self::Vibrato {
                depth_cents,
                rate_hz,
            } => {
                if !depth_cents.is_finite() || !(0.0..=200.0).contains(depth_cents) {
                    return Err(GuitarFingeringTabError::InvalidTechnique {
                        reason: format!("揉弦深度 {depth_cents} 超出 0.0..=200.0 音分"),
                    });
                }
                if !rate_hz.is_finite() || !(0.1..=20.0).contains(rate_hz) {
                    return Err(GuitarFingeringTabError::InvalidTechnique {
                        reason: format!("揉弦速率 {rate_hz} 超出 0.1..=20.0 Hz"),
                    });
                }
                Ok(())
            }
            Self::PalmMute { depth } => {
                if !depth.is_finite() || !(0.0..=1.0).contains(depth) {
                    return Err(GuitarFingeringTabError::InvalidTechnique {
                        reason: format!("护弦闷音深度 {depth} 超出 0.0..=1.0"),
                    });
                }
                Ok(())
            }
            Self::Harmonic { touch_fret, .. } => {
                if *touch_fret > max_fret.saturating_add(12) {
                    return Err(GuitarFingeringTabError::InvalidTechnique {
                        reason: format!("泛音触点品位 {touch_fret} 超出合法范围"),
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum NoteDuration {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl NoteDuration {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Whole => "1",
            Self::Half => "2",
            Self::Quarter => "4",
            Self::Eighth => "8",
            Self::Sixteenth => "16",
            Self::ThirtySecond => "32",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "1" => Some(Self::Whole),
            "2" => Some(Self::Half),
            "4" => Some(Self::Quarter),
            "8" => Some(Self::Eighth),
            "16" => Some(Self::Sixteenth),
            "32" => Some(Self::ThirtySecond),
            _ => None,
        }
    }

    pub fn ticks(self, ppq: u32) -> u64 {
        let quarter = u64::from(ppq.max(1));
        match self {
            Self::Whole => quarter.saturating_mul(4),
            Self::Half => quarter.saturating_mul(2),
            Self::Quarter => quarter,
            Self::Eighth => (quarter / 2).max(1),
            Self::Sixteenth => (quarter / 4).max(1),
            Self::ThirtySecond => (quarter / 8).max(1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StrumDirection {
    None,
    Down,
    Up,
    BrushDown,
    BrushUp,
    ArpeggioDown,
    ArpeggioUp,
}

impl StrumDirection {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Down => "down",
            Self::Up => "up",
            Self::BrushDown => "brush_down",
            Self::BrushUp => "brush_up",
            Self::ArpeggioDown => "arpeggio_down",
            Self::ArpeggioUp => "arpeggio_up",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "none" => Some(Self::None),
            "down" => Some(Self::Down),
            "up" => Some(Self::Up),
            "brush_down" => Some(Self::BrushDown),
            "brush_up" => Some(Self::BrushUp),
            "arpeggio_down" => Some(Self::ArpeggioDown),
            "arpeggio_up" => Some(Self::ArpeggioUp),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabNoteEvent {
    pub note_id: u64,
    pub position: FretPosition,
    pub velocity: u8,
    pub dead_note: bool,
    pub tied: bool,
    pub techniques: Vec<GuitarTechnique>,
}

impl TabNoteEvent {
    pub fn new(note_id: u64, string_index: u8, fret: u8) -> Self {
        Self {
            note_id,
            position: FretPosition { string_index, fret },
            velocity: 100,
            dead_note: false,
            tied: false,
            techniques: Vec::new(),
        }
    }

    pub fn validate(&self, tuning: &StringTuningProfile) -> Result<(), GuitarFingeringTabError> {
        if usize::from(self.position.string_index) >= tuning.string_count() {
            return Err(GuitarFingeringTabError::InvalidFretPosition {
                string_index: self.position.string_index,
                fret: self.position.fret,
                reason: format!("弦索引超出调弦总弦数 {}", tuning.string_count()),
            });
        }
        if !self.dead_note
            && (self.position.fret < tuning.capo_fret || self.position.fret > tuning.fret_count)
        {
            return Err(GuitarFingeringTabError::InvalidFretPosition {
                string_index: self.position.string_index,
                fret: self.position.fret,
                reason: format!(
                    "品位超出当前有效范围 {}..={}",
                    tuning.capo_fret, tuning.fret_count
                ),
            });
        }
        if self.velocity == 0 || self.velocity > 127 {
            return Err(GuitarFingeringTabError::ValidationError {
                reason: format!("音符 {} 力度 {} 超出 1..=127", self.note_id, self.velocity),
            });
        }
        for tech in &self.techniques {
            tech.validate(tuning.fret_count)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabBeat {
    pub beat_index: u16,
    pub duration: NoteDuration,
    pub dotted: bool,
    pub tuplet_numerator: Option<u8>,
    pub strum: StrumDirection,
    pub chord_symbol: Option<String>,
    pub notes: Vec<TabNoteEvent>,
}

impl TabBeat {
    pub fn new(beat_index: u16, duration: NoteDuration, notes: Vec<TabNoteEvent>) -> Self {
        Self {
            beat_index,
            duration,
            dotted: false,
            tuplet_numerator: None,
            strum: StrumDirection::None,
            chord_symbol: None,
            notes,
        }
    }

    pub fn validate(&self, tuning: &StringTuningProfile) -> Result<(), GuitarFingeringTabError> {
        if let Some(num) = self.tuplet_numerator
            && !(2..=15).contains(&num)
        {
            return Err(GuitarFingeringTabError::ValidationError {
                reason: format!("连音分子 {num} 超出合法范围 2..=15"),
            });
        }
        let mut used_strings = [false; MAX_GUITAR_STRINGS];
        for note in &self.notes {
            note.validate(tuning)?;
            let idx = usize::from(note.position.string_index);
            if let Some(slot) = used_strings.get_mut(idx) {
                if *slot {
                    return Err(GuitarFingeringTabError::ValidationError {
                        reason: format!("同一拍中第 {idx} 弦重复出现多个音符"),
                    });
                }
                *slot = true;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabMeasure {
    pub measure_number: u32,
    pub time_signature_num: u8,
    pub time_signature_den: u8,
    pub tempo_bpm: Option<u16>,
    pub marker: Option<String>,
    pub beats: Vec<TabBeat>,
}

impl TabMeasure {
    pub fn new(measure_number: u32, time_signature_num: u8, time_signature_den: u8) -> Self {
        Self {
            measure_number,
            time_signature_num,
            time_signature_den,
            tempo_bpm: None,
            marker: None,
            beats: Vec::new(),
        }
    }

    pub fn validate(&self, tuning: &StringTuningProfile) -> Result<(), GuitarFingeringTabError> {
        if self.measure_number == 0 {
            return Err(GuitarFingeringTabError::ValidationError {
                reason: "小节号必须从 1 开始".to_string(),
            });
        }
        if self.time_signature_num == 0 || self.time_signature_num > 32 {
            return Err(GuitarFingeringTabError::ValidationError {
                reason: format!("拍号分子 {} 超出 1..=32", self.time_signature_num),
            });
        }
        if !matches!(self.time_signature_den, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(GuitarFingeringTabError::ValidationError {
                reason: format!(
                    "拍号分母 {} 必须为 2 的幂 (1..=32)",
                    self.time_signature_den
                ),
            });
        }
        if let Some(bpm) = self.tempo_bpm
            && !(20..=400).contains(&bpm)
        {
            return Err(GuitarFingeringTabError::ValidationError {
                reason: format!("小节速度 {bpm} BPM 超出 20..=400"),
            });
        }
        for beat in &self.beats {
            beat.validate(tuning)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabTrack {
    pub track_id: u32,
    pub name: String,
    pub tuning: StringTuningProfile,
    pub measures: Vec<TabMeasure>,
}

impl TabTrack {
    pub fn validate(&self) -> Result<(), GuitarFingeringTabError> {
        self.tuning.validate()?;
        for measure in &self.measures {
            measure.validate(&self.tuning)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TabDocument {
    pub title: String,
    pub artist: String,
    pub tempo_bpm: u16,
    pub tuning: StringTuningProfile,
    pub measures: Vec<TabMeasure>,
    pub extra_tracks: BTreeMap<u32, TabTrack>,
    pub metadata: BTreeMap<String, String>,
}

impl TabDocument {
    pub fn new(title: impl Into<String>, tuning: StringTuningProfile, tempo_bpm: u16) -> Self {
        Self {
            title: title.into(),
            artist: String::new(),
            tempo_bpm,
            tuning,
            measures: Vec::new(),
            extra_tracks: BTreeMap::new(),
            metadata: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), GuitarFingeringTabError> {
        if !(20..=400).contains(&self.tempo_bpm) {
            return Err(GuitarFingeringTabError::ValidationError {
                reason: format!("文档速度 {} BPM 超出 20..=400", self.tempo_bpm),
            });
        }
        self.tuning.validate()?;
        for measure in &self.measures {
            measure.validate(&self.tuning)?;
        }
        for track in self.extra_tracks.values() {
            track.validate()?;
        }
        Ok(())
    }

    pub fn total_note_count(&self) -> usize {
        self.measures
            .iter()
            .flat_map(|m| m.beats.iter())
            .map(|b| b.notes.len())
            .sum()
    }
}
