use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_STAFF_SPACE_SP: f64 = 0.6;
const MAX_STAFF_SPACE_SP: f64 = 2.5;
const MIN_STRING_SPACING_SP: f64 = 1.0;
const MAX_STRING_SPACING_SP: f64 = 2.5;
const MIN_MAX_FRET: u8 = 12;
const MAX_ALLOWED_FRET: u8 = 24;
const MIN_CAPO_BANNER_CLEARANCE_SP: f64 = 0.8;
const MIN_FINGERING_CLEARANCE_SP: f64 = 0.4;
const MIN_HORIZONTAL_GAP_SP: f64 = 0.15;
const MIN_FINGER_SPAN_FRETS: u8 = 3;
const MAX_FINGER_SPAN_FRETS: u8 = 6;
const MIN_STRETCH_WARNING_FRETS: u8 = 4;
const MAX_STRETCH_WARNING_FRETS: u8 = 7;
const DEFAULT_TICK_STEP_SP: f64 = 2.4;
const TICKS_PER_COLUMN: f64 = 120.0;
const GLYPH_CHAR_WIDTH_SP: f64 = 0.62;
const GLYPH_HEIGHT_SP: f64 = 0.92;
const TAG_CHAR_WIDTH_SP: f64 = 0.52;
const TAG_HEIGHT_SP: f64 = 0.78;
const TAG_STACK_GAP_SP: f64 = 0.18;
const BANNER_HEIGHT_SP: f64 = 1.05;
const INLINE_OFFSET_SP: f64 = 0.22;
const MAX_COLLISION_ITERS: u32 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuitarTabCapoFretError {
    InvalidStaffSpace,
    InvalidStringSpacing,
    InvalidMaxFret {
        max_fret: u8,
    },
    InvalidClearance {
        field: &'static str,
    },
    InvalidFingerSpanConfig,
    EmptyTuning,
    InvalidStringIndex {
        string_index: u8,
        string_count: u8,
    },
    InvalidCapoFret {
        capo_fret: u8,
        max_fret: u8,
    },
    EmptyCapoCoverage,
    IncompleteFullCapoCoverage {
        expected: u8,
        actual: usize,
    },
    FretExceedsInstrumentMax {
        note_id: u64,
        sounding_fret: u8,
        max_fret: u8,
    },
    FretBehindCapo {
        note_id: u64,
        string_index: u8,
        sounding_fret: u8,
        capo_fret: u8,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    MidiPitchOverflow {
        note_id: u64,
        open_midi: u8,
        sounding_fret: u8,
    },
}

impl fmt::Display for GuitarTabCapoFretError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStaffSpace => {
                write!(f, "谱线间距必须在 0.6 至 2.5 之间且为有限数值")
            }
            Self::InvalidStringSpacing => {
                write!(f, "琴弦间距必须在 1.0 至 2.5 之间且为有限数值")
            }
            Self::InvalidMaxFret { max_fret } => {
                write!(f, "最大品位数 {max_fret} 超出允许范围（12 至 24）")
            }
            Self::InvalidClearance { field } => {
                write!(f, "排版净空参数 {field} 无效或低于最小安全阈值")
            }
            Self::InvalidFingerSpanConfig => {
                write!(f, "指法跨品阈值配置无效，跨度警告值必须大于等于舒适跨度")
            }
            Self::EmptyTuning => write!(f, "吉他定弦表不能为空"),
            Self::InvalidStringIndex {
                string_index,
                string_count,
            } => write!(f, "弦号 {string_index} 超出有效范围（1 至 {string_count}）"),
            Self::InvalidCapoFret {
                capo_fret,
                max_fret,
            } => write!(f, "变调夹品位 {capo_fret} 超出允许范围（1 至 {max_fret}）"),
            Self::EmptyCapoCoverage => write!(f, "变调夹覆盖弦集合不能为空"),
            Self::IncompleteFullCapoCoverage { expected, actual } => write!(
                f,
                "全夹变调夹必须覆盖全部 {expected} 根琴弦，当前仅覆盖 {actual} 根"
            ),
            Self::FretExceedsInstrumentMax {
                note_id,
                sounding_fret,
                max_fret,
            } => write!(
                f,
                "音符 {note_id} 的实际品位 {sounding_fret} 超过乐器最大品位 {max_fret}"
            ),
            Self::FretBehindCapo {
                note_id,
                string_index,
                sounding_fret,
                capo_fret,
            } => write!(
                f,
                "音符 {note_id}（第 {string_index} 弦）实际品位 {sounding_fret} 低于变调夹品位 {capo_fret}"
            ),
            Self::DuplicateNoteId { note_id } => {
                write!(f, "存在重复的音符编号：{note_id}")
            }
            Self::MidiPitchOverflow {
                note_id,
                open_midi,
                sounding_fret,
            } => write!(
                f,
                "音符 {note_id} 的音高（空弦 {open_midi} + {sounding_fret} 品）超出 MIDI 范围 0 至 127"
            ),
        }
    }
}

impl std::error::Error for GuitarTabCapoFretError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapoKind {
    Full,
    PartialTreble,
    PartialBass,
    DropCapo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GuitarTuningPreset {
    StandardE,
    DropD,
    OpenG,
    Dadgad,
    HalfStepDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeftHandFinger {
    Open,
    Index,
    Middle,
    Ring,
    Pinky,
    Thumb,
}

impl LeftHandFinger {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Open => "0",
            Self::Index => "1",
            Self::Middle => "2",
            Self::Ring => "3",
            Self::Pinky => "4",
            Self::Thumb => "T",
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Open => "空弦",
            Self::Index => "食指",
            Self::Middle => "中指",
            Self::Ring => "无名指",
            Self::Pinky => "小指",
            Self::Thumb => "拇指",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RightHandFinger {
    ThumbP,
    IndexI,
    MiddleM,
    RingA,
    PinkyC,
}

impl RightHandFinger {
    pub fn short_label(self) -> &'static str {
        match self {
            Self::ThumbP => "p",
            Self::IndexI => "i",
            Self::MiddleM => "m",
            Self::RingA => "a",
            Self::PinkyC => "c",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FretNumberMode {
    RelativeToCapo,
    AbsoluteFromNut,
    DualAnnotated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapoDisplayStyle {
    RomanNumeral,
    ArabicNumeral,
    CompactTag,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FingeringPlacement {
    AboveTab,
    BelowTab,
    InlineBesideNumber,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuitarTuning {
    pub preset: GuitarTuningPreset,
    pub open_midi_by_string: BTreeMap<u8, u8>,
}

impl GuitarTuning {
    pub fn from_preset(preset: GuitarTuningPreset) -> Self {
        let pitches: [u8; 6] = match preset {
            GuitarTuningPreset::StandardE => [64, 59, 55, 50, 45, 40],
            GuitarTuningPreset::DropD => [64, 59, 55, 50, 45, 38],
            GuitarTuningPreset::OpenG => [62, 59, 55, 50, 43, 38],
            GuitarTuningPreset::Dadgad => [62, 57, 55, 50, 45, 38],
            GuitarTuningPreset::HalfStepDown => [63, 58, 54, 49, 44, 39],
        };
        let mut open_midi_by_string = BTreeMap::new();
        for (idx, midi) in pitches.iter().enumerate() {
            open_midi_by_string.insert((idx + 1) as u8, *midi);
        }
        Self {
            preset,
            open_midi_by_string,
        }
    }

    pub fn string_count(&self) -> u8 {
        self.open_midi_by_string.len() as u8
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapoSpec {
    pub kind: CapoKind,
    pub fret: u8,
    pub covered_strings: BTreeSet<u8>,
    pub label_style: CapoDisplayStyle,
}

impl CapoSpec {
    pub fn full_six_string(fret: u8, label_style: CapoDisplayStyle) -> Self {
        let mut covered_strings = BTreeSet::new();
        for string_index in 1..=6 {
            covered_strings.insert(string_index);
        }
        Self {
            kind: CapoKind::Full,
            fret,
            covered_strings,
            label_style,
        }
    }

    pub fn covers_string(&self, string_index: u8) -> bool {
        self.covered_strings.contains(&string_index)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabNoteSpec {
    pub note_id: u64,
    pub tick: u32,
    pub string_index: u8,
    pub sounding_fret: u8,
    pub left_finger: Option<LeftHandFinger>,
    pub right_finger: Option<RightHandFinger>,
    pub is_barre: bool,
    pub is_harmonic: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CapoLayoutConfig {
    pub staff_space_sp: f64,
    pub string_spacing_sp: f64,
    pub max_fret: u8,
    pub fret_number_mode: FretNumberMode,
    pub left_fingering_placement: FingeringPlacement,
    pub right_fingering_placement: FingeringPlacement,
    pub capo_banner_clearance_sp: f64,
    pub fingering_clearance_sp: f64,
    pub min_horizontal_gap_sp: f64,
    pub max_finger_span_frets: u8,
    pub max_stretch_warning_frets: u8,
}

impl Default for CapoLayoutConfig {
    fn default() -> Self {
        Self {
            staff_space_sp: 1.0,
            string_spacing_sp: 1.5,
            max_fret: 24,
            fret_number_mode: FretNumberMode::RelativeToCapo,
            left_fingering_placement: FingeringPlacement::AboveTab,
            right_fingering_placement: FingeringPlacement::BelowTab,
            capo_banner_clearance_sp: 1.6,
            fingering_clearance_sp: 0.9,
            min_horizontal_gap_sp: 0.35,
            max_finger_span_frets: 4,
            max_stretch_warning_frets: 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LayoutRect {
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    pub fn overlap_area(&self, other: &Self) -> f64 {
        let overlap_w = self.right().min(other.right()) - self.x.max(other.x);
        let overlap_h = self.bottom().min(other.bottom()) - self.y.max(other.y);
        if overlap_w > 0.0 && overlap_h > 0.0 {
            overlap_w * overlap_h
        } else {
            0.0
        }
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.overlap_area(other) > 0.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedFretGlyph {
    pub note_id: u64,
    pub string_index: u8,
    pub tick: u32,
    pub displayed_text: String,
    pub relative_fret: Option<u8>,
    pub absolute_fret: u8,
    pub sounding_midi: u8,
    pub is_harmonic: bool,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedFingeringTag {
    pub note_id: u64,
    pub is_left_hand: bool,
    pub label: String,
    pub placement: FingeringPlacement,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CapoBannerLayout {
    pub text: String,
    pub fret: u8,
    pub covered_range_text: String,
    pub rect: LayoutRect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpanWarning {
    pub tick: u32,
    pub min_fret: u8,
    pub max_fret: u8,
    pub span: u8,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CapoFretFingeringLayoutPlan {
    pub capo_banner: Option<CapoBannerLayout>,
    pub fret_glyphs: Vec<PlacedFretGlyph>,
    pub fingering_tags: Vec<PlacedFingeringTag>,
    pub span_warnings: Vec<SpanWarning>,
    pub collision_resolutions: u32,
    pub staff_height_sp: f64,
    pub total_bounds: LayoutRect,
    pub note_count_by_string: BTreeMap<u8, usize>,
}

pub fn roman_numeral_fret(fret: u8) -> &'static str {
    match fret {
        1 => "I",
        2 => "II",
        3 => "III",
        4 => "IV",
        5 => "V",
        6 => "VI",
        7 => "VII",
        8 => "VIII",
        9 => "IX",
        10 => "X",
        11 => "XI",
        12 => "XII",
        _ => "?",
    }
}

pub fn validate_config(config: &CapoLayoutConfig) -> Result<(), GuitarTabCapoFretError> {
    if !config.staff_space_sp.is_finite()
        || !(MIN_STAFF_SPACE_SP..=MAX_STAFF_SPACE_SP).contains(&config.staff_space_sp)
    {
        return Err(GuitarTabCapoFretError::InvalidStaffSpace);
    }
    if !config.string_spacing_sp.is_finite()
        || !(MIN_STRING_SPACING_SP..=MAX_STRING_SPACING_SP).contains(&config.string_spacing_sp)
    {
        return Err(GuitarTabCapoFretError::InvalidStringSpacing);
    }
    if !(MIN_MAX_FRET..=MAX_ALLOWED_FRET).contains(&config.max_fret) {
        return Err(GuitarTabCapoFretError::InvalidMaxFret {
            max_fret: config.max_fret,
        });
    }
    if !config.capo_banner_clearance_sp.is_finite()
        || config.capo_banner_clearance_sp < MIN_CAPO_BANNER_CLEARANCE_SP
    {
        return Err(GuitarTabCapoFretError::InvalidClearance {
            field: "变调夹横幅净空",
        });
    }
    if !config.fingering_clearance_sp.is_finite()
        || config.fingering_clearance_sp < MIN_FINGERING_CLEARANCE_SP
    {
        return Err(GuitarTabCapoFretError::InvalidClearance {
            field: "指法标注净空",
        });
    }
    if !config.min_horizontal_gap_sp.is_finite()
        || config.min_horizontal_gap_sp < MIN_HORIZONTAL_GAP_SP
    {
        return Err(GuitarTabCapoFretError::InvalidClearance {
            field: "水平最小间距",
        });
    }
    if !(MIN_FINGER_SPAN_FRETS..=MAX_FINGER_SPAN_FRETS).contains(&config.max_finger_span_frets)
        || !(MIN_STRETCH_WARNING_FRETS..=MAX_STRETCH_WARNING_FRETS)
            .contains(&config.max_stretch_warning_frets)
        || config.max_stretch_warning_frets < config.max_finger_span_frets
    {
        return Err(GuitarTabCapoFretError::InvalidFingerSpanConfig);
    }
    Ok(())
}

pub fn validate_tuning(tuning: &GuitarTuning) -> Result<(), GuitarTabCapoFretError> {
    if tuning.open_midi_by_string.is_empty() {
        return Err(GuitarTabCapoFretError::EmptyTuning);
    }
    let string_count = tuning.string_count();
    for expected in 1..=string_count {
        if !tuning.open_midi_by_string.contains_key(&expected) {
            return Err(GuitarTabCapoFretError::InvalidStringIndex {
                string_index: expected,
                string_count,
            });
        }
    }
    Ok(())
}

pub fn validate_capo(
    capo: &CapoSpec,
    tuning: &GuitarTuning,
    max_fret: u8,
) -> Result<(), GuitarTabCapoFretError> {
    let string_count = tuning.string_count();
    let max_capo = max_fret.min(12);
    if capo.fret == 0 || capo.fret > max_capo {
        return Err(GuitarTabCapoFretError::InvalidCapoFret {
            capo_fret: capo.fret,
            max_fret: max_capo,
        });
    }
    if capo.covered_strings.is_empty() {
        return Err(GuitarTabCapoFretError::EmptyCapoCoverage);
    }
    for &string_index in &capo.covered_strings {
        if string_index == 0 || string_index > string_count {
            return Err(GuitarTabCapoFretError::InvalidStringIndex {
                string_index,
                string_count,
            });
        }
    }
    if capo.kind == CapoKind::Full && capo.covered_strings.len() != string_count as usize {
        return Err(GuitarTabCapoFretError::IncompleteFullCapoCoverage {
            expected: string_count,
            actual: capo.covered_strings.len(),
        });
    }
    Ok(())
}

pub fn effective_capo_fret(capo: Option<&CapoSpec>, string_index: u8) -> u8 {
    match capo {
        Some(spec) if spec.covers_string(string_index) => spec.fret,
        _ => 0,
    }
}

pub fn format_capo_banner_text(capo: &CapoSpec) -> (String, String) {
    let range_text = match (
        capo.covered_strings.iter().next(),
        capo.covered_strings.iter().next_back(),
    ) {
        (Some(&first), Some(&last)) if first == last => format!("第{first}弦"),
        (Some(&first), Some(&last)) => format!("第{first}-{last}弦"),
        _ => String::new(),
    };
    let core_text = match capo.label_style {
        CapoDisplayStyle::RomanNumeral => format!("Capo {}", roman_numeral_fret(capo.fret)),
        CapoDisplayStyle::ArabicNumeral => format!("Capo {}", capo.fret),
        CapoDisplayStyle::CompactTag => format!("C{}", capo.fret),
    };
    let full_text = match capo.kind {
        CapoKind::Full => core_text,
        CapoKind::PartialTreble => format!("{core_text}（高音部分夹 {range_text}）"),
        CapoKind::PartialBass => format!("{core_text}（低音部分夹 {range_text}）"),
        CapoKind::DropCapo => format!("{core_text}（降弦夹 {range_text}）"),
    };
    (full_text, range_text)
}

pub fn format_fret_label(
    sounding_fret: u8,
    capo_fret: u8,
    mode: FretNumberMode,
    is_harmonic: bool,
) -> (String, Option<u8>) {
    let relative = if capo_fret > 0 && sounding_fret >= capo_fret {
        Some(sounding_fret - capo_fret)
    } else if capo_fret == 0 {
        Some(sounding_fret)
    } else {
        None
    };
    let base = match mode {
        FretNumberMode::RelativeToCapo => match relative {
            Some(rel) => format!("{rel}"),
            None => format!("{sounding_fret}"),
        },
        FretNumberMode::AbsoluteFromNut => format!("{sounding_fret}"),
        FretNumberMode::DualAnnotated => match (capo_fret, relative) {
            (cf, Some(rel)) if cf > 0 => format!("{rel}({sounding_fret})"),
            _ => format!("{sounding_fret}"),
        },
    };
    let displayed = if is_harmonic {
        format!("<{base}>")
    } else {
        base
    };
    (displayed, relative)
}

pub fn build_layout_plan(
    config: &CapoLayoutConfig,
    tuning: &GuitarTuning,
    capo: Option<&CapoSpec>,
    notes: &[TabNoteSpec],
) -> Result<CapoFretFingeringLayoutPlan, GuitarTabCapoFretError> {
    validate_config(config)?;
    validate_tuning(tuning)?;
    if let Some(spec) = capo {
        validate_capo(spec, tuning, config.max_fret)?;
    }

    let string_count = tuning.string_count();
    let mut seen_ids = BTreeSet::new();
    let mut sorted_notes: BTreeMap<(u32, u8, u64), &TabNoteSpec> = BTreeMap::new();

    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(GuitarTabCapoFretError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if note.string_index == 0 || note.string_index > string_count {
            return Err(GuitarTabCapoFretError::InvalidStringIndex {
                string_index: note.string_index,
                string_count,
            });
        }
        if note.sounding_fret > config.max_fret {
            return Err(GuitarTabCapoFretError::FretExceedsInstrumentMax {
                note_id: note.note_id,
                sounding_fret: note.sounding_fret,
                max_fret: config.max_fret,
            });
        }
        let capo_fret = effective_capo_fret(capo, note.string_index);
        if capo_fret > 0 && note.sounding_fret < capo_fret {
            return Err(GuitarTabCapoFretError::FretBehindCapo {
                note_id: note.note_id,
                string_index: note.string_index,
                sounding_fret: note.sounding_fret,
                capo_fret,
            });
        }
        let open_midi = tuning
            .open_midi_by_string
            .get(&note.string_index)
            .copied()
            .unwrap_or(0);
        if u16::from(open_midi) + u16::from(note.sounding_fret) > 127 {
            return Err(GuitarTabCapoFretError::MidiPitchOverflow {
                note_id: note.note_id,
                open_midi,
                sounding_fret: note.sounding_fret,
            });
        }
        sorted_notes.insert((note.tick, note.string_index, note.note_id), note);
    }

    let scale = config.staff_space_sp;
    let string_step = config.string_spacing_sp * scale;
    let staff_height_sp = if string_count > 1 {
        f64::from(string_count - 1) * string_step
    } else {
        string_step
    };

    let mut fret_glyphs = Vec::with_capacity(sorted_notes.len());
    let mut fingering_tags = Vec::new();
    let mut note_count_by_string: BTreeMap<u8, usize> = BTreeMap::new();
    let mut fretted_by_tick: BTreeMap<u32, Vec<u8>> = BTreeMap::new();
    let mut min_x_by_tick: BTreeMap<u32, f64> = BTreeMap::new();
    let mut next_column_x = 0.0_f64;
    let mut prev_tick: Option<u32> = None;

    for note in sorted_notes.values() {
        let col_x = match prev_tick {
            Some(pt) if pt == note.tick => min_x_by_tick.get(&note.tick).copied().unwrap_or(0.0),
            Some(pt) => {
                let delta_ticks = f64::from(note.tick.saturating_sub(pt));
                let step = (delta_ticks / TICKS_PER_COLUMN).max(1.0) * DEFAULT_TICK_STEP_SP * scale;
                let proposed = next_column_x + step;
                next_column_x = proposed;
                proposed
            }
            None => 0.0,
        };
        prev_tick = Some(note.tick);
        min_x_by_tick.insert(note.tick, col_x);

        let capo_fret = effective_capo_fret(capo, note.string_index);
        let (displayed_text, relative_fret) = format_fret_label(
            note.sounding_fret,
            capo_fret,
            config.fret_number_mode,
            note.is_harmonic,
        );
        let open_midi = tuning
            .open_midi_by_string
            .get(&note.string_index)
            .copied()
            .unwrap_or(0);
        let sounding_midi = open_midi.saturating_add(note.sounding_fret);

        let glyph_w = (displayed_text.chars().count() as f64 * GLYPH_CHAR_WIDTH_SP * scale)
            .max(GLYPH_CHAR_WIDTH_SP * scale);
        let glyph_h = GLYPH_HEIGHT_SP * scale;
        let string_y = f64::from(note.string_index - 1) * string_step;
        let rect = LayoutRect {
            x: col_x,
            y: string_y - glyph_h * 0.5,
            width: glyph_w,
            height: glyph_h,
        };

        fret_glyphs.push(PlacedFretGlyph {
            note_id: note.note_id,
            string_index: note.string_index,
            tick: note.tick,
            displayed_text,
            relative_fret,
            absolute_fret: note.sounding_fret,
            sounding_midi,
            is_harmonic: note.is_harmonic,
            rect,
        });

        *note_count_by_string.entry(note.string_index).or_insert(0) += 1;

        if let Some(rel) = relative_fret
            && rel > 0
            && !note.is_harmonic
        {
            fretted_by_tick.entry(note.tick).or_default().push(rel);
        }

        if let Some(lf) = note.left_finger {
            let label = if note.is_barre {
                format!("B{}", lf.short_label())
            } else {
                lf.short_label().to_string()
            };
            let tag_w = (label.chars().count() as f64 * TAG_CHAR_WIDTH_SP * scale)
                .max(TAG_CHAR_WIDTH_SP * scale);
            let tag_h = TAG_HEIGHT_SP * scale;
            let tag_rect = initial_tag_rect(
                rect,
                tag_w,
                tag_h,
                config.left_fingering_placement,
                staff_height_sp,
                config.fingering_clearance_sp * scale,
            );
            fingering_tags.push(PlacedFingeringTag {
                note_id: note.note_id,
                is_left_hand: true,
                label,
                placement: config.left_fingering_placement,
                rect: tag_rect,
            });
        }

        if let Some(rf) = note.right_finger {
            let label = rf.short_label().to_string();
            let tag_w = (label.chars().count() as f64 * TAG_CHAR_WIDTH_SP * scale)
                .max(TAG_CHAR_WIDTH_SP * scale);
            let tag_h = TAG_HEIGHT_SP * scale;
            let tag_rect = initial_tag_rect(
                rect,
                tag_w,
                tag_h,
                config.right_fingering_placement,
                staff_height_sp,
                config.fingering_clearance_sp * scale,
            );
            fingering_tags.push(PlacedFingeringTag {
                note_id: note.note_id,
                is_left_hand: false,
                label,
                placement: config.right_fingering_placement,
                rect: tag_rect,
            });
        }
    }

    let collision_resolutions = resolve_all_collisions(
        &mut fret_glyphs,
        &mut fingering_tags,
        config.min_horizontal_gap_sp * scale,
        TAG_STACK_GAP_SP * scale,
    );

    let mut span_warnings = Vec::new();
    for (tick, frets) in &fretted_by_tick {
        if frets.len() >= 2
            && let (Some(&min_f), Some(&max_f)) = (frets.iter().min(), frets.iter().max())
        {
            let span = max_f.saturating_sub(min_f);
            if span >= config.max_stretch_warning_frets {
                span_warnings.push(SpanWarning {
                    tick: *tick,
                    min_fret: min_f,
                    max_fret: max_f,
                    span,
                    message: format!(
                        "拍点 {tick} 存在超大幅度指法跨度（第 {min_f} 至 {max_f} 品，跨 {span} 品）"
                    ),
                });
            }
        }
    }

    let mut highest_y = 0.0_f64;
    let mut max_right = 0.0_f64;
    let mut lowest_y = staff_height_sp;
    for glyph in &fret_glyphs {
        highest_y = highest_y.min(glyph.rect.y);
        max_right = max_right.max(glyph.rect.right());
        lowest_y = lowest_y.max(glyph.rect.bottom());
    }
    for tag in &fingering_tags {
        highest_y = highest_y.min(tag.rect.y);
        max_right = max_right.max(tag.rect.right());
        lowest_y = lowest_y.max(tag.rect.bottom());
    }

    let capo_banner = capo.map(|spec| {
        let (text, covered_range_text) = format_capo_banner_text(spec);
        let width = (text.chars().count() as f64 * TAG_CHAR_WIDTH_SP * scale).max(4.0 * scale);
        let height = BANNER_HEIGHT_SP * scale;
        let y = highest_y - config.capo_banner_clearance_sp * scale - height;
        let rect = LayoutRect {
            x: 0.0,
            y,
            width,
            height,
        };
        highest_y = highest_y.min(rect.y);
        max_right = max_right.max(rect.right());
        CapoBannerLayout {
            text,
            fret: spec.fret,
            covered_range_text,
            rect,
        }
    });

    let total_bounds = LayoutRect {
        x: 0.0,
        y: highest_y,
        width: max_right.max(0.0),
        height: (lowest_y - highest_y).max(staff_height_sp),
    };

    Ok(CapoFretFingeringLayoutPlan {
        capo_banner,
        fret_glyphs,
        fingering_tags,
        span_warnings,
        collision_resolutions,
        staff_height_sp,
        total_bounds,
        note_count_by_string,
    })
}

fn initial_tag_rect(
    glyph_rect: LayoutRect,
    tag_w: f64,
    tag_h: f64,
    placement: FingeringPlacement,
    staff_height_sp: f64,
    clearance: f64,
) -> LayoutRect {
    match placement {
        FingeringPlacement::AboveTab => LayoutRect {
            x: glyph_rect.x + (glyph_rect.width - tag_w) * 0.5,
            y: -clearance - tag_h,
            width: tag_w,
            height: tag_h,
        },
        FingeringPlacement::BelowTab => LayoutRect {
            x: glyph_rect.x + (glyph_rect.width - tag_w) * 0.5,
            y: staff_height_sp + clearance,
            width: tag_w,
            height: tag_h,
        },
        FingeringPlacement::InlineBesideNumber => LayoutRect {
            x: glyph_rect.right() + INLINE_OFFSET_SP,
            y: glyph_rect.y + (glyph_rect.height - tag_h) * 0.5,
            width: tag_w,
            height: tag_h,
        },
    }
}

fn resolve_all_collisions(
    glyphs: &mut [PlacedFretGlyph],
    tags: &mut [PlacedFingeringTag],
    min_h_gap: f64,
    stack_gap: f64,
) -> u32 {
    let mut resolutions = 0_u32;

    for _ in 0..MAX_COLLISION_ITERS {
        let mut moved = false;
        for i in 0..glyphs.len() {
            for j in (i + 1)..glyphs.len() {
                if glyphs[i].string_index == glyphs[j].string_index
                    && glyphs[j].rect.x < glyphs[i].rect.right() + min_h_gap
                {
                    let shift = glyphs[i].rect.right() + min_h_gap - glyphs[j].rect.x;
                    if shift > 0.0 {
                        let moved_note_id = glyphs[j].note_id;
                        glyphs[j].rect.x += shift;
                        for tag in tags.iter_mut() {
                            if tag.note_id == moved_note_id {
                                tag.rect.x += shift;
                            }
                        }
                        resolutions += 1;
                        moved = true;
                    }
                }
            }
        }
        if !moved {
            break;
        }
    }

    for _ in 0..MAX_COLLISION_ITERS {
        let mut moved = false;
        for i in 0..tags.len() {
            for j in (i + 1)..tags.len() {
                if tags[i].rect.intersects(&tags[j].rect) {
                    let step = tags[j].rect.height + stack_gap;
                    match tags[j].placement {
                        FingeringPlacement::AboveTab => {
                            tags[j].rect.y = tags[i].rect.y - step;
                        }
                        FingeringPlacement::BelowTab => {
                            tags[j].rect.y = tags[i].rect.bottom() + stack_gap;
                        }
                        FingeringPlacement::InlineBesideNumber => {
                            tags[j].rect.x = tags[i].rect.right() + stack_gap;
                        }
                    }
                    resolutions += 1;
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }

    resolutions
}

pub fn verify_zero_collisions(plan: &CapoFretFingeringLayoutPlan) -> bool {
    for i in 0..plan.fret_glyphs.len() {
        for j in (i + 1)..plan.fret_glyphs.len() {
            if plan.fret_glyphs[i]
                .rect
                .intersects(&plan.fret_glyphs[j].rect)
            {
                return false;
            }
        }
    }
    for i in 0..plan.fingering_tags.len() {
        for j in (i + 1)..plan.fingering_tags.len() {
            if plan.fingering_tags[i]
                .rect
                .intersects(&plan.fingering_tags[j].rect)
            {
                return false;
            }
        }
        for glyph in &plan.fret_glyphs {
            if plan.fingering_tags[i].rect.intersects(&glyph.rect) {
                return false;
            }
        }
    }
    if let Some(banner) = &plan.capo_banner {
        for glyph in &plan.fret_glyphs {
            if banner.rect.intersects(&glyph.rect) {
                return false;
            }
        }
        for tag in &plan.fingering_tags {
            if banner.rect.intersects(&tag.rect) {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests;
