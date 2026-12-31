use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

pub const DEFAULT_MIN_MULTI_REST_BARS: u32 = 2;
pub const MAX_MIDI_PITCH: u8 = 127;
pub const MIN_KEY_FIFTHS: i8 = -7;
pub const MAX_KEY_FIFTHS: i8 = 7;
pub const MIN_TEMPO_BPM: u16 = 20;
pub const MAX_TEMPO_BPM: u16 = 320;
pub const DEFAULT_PPQ: u32 = 960;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
    Percussion,
}

impl ClefKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Bass => "低音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Percussion => "打击乐谱号",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::Treble => "G",
            Self::Bass => "F",
            Self::Alto => "C3",
            Self::Tenor => "C4",
            Self::Percussion => "P",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyMode {
    Major,
    Minor,
}

impl KeyMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Major => "大调",
            Self::Minor => "小调",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeySignature {
    pub fifths: i8,
    pub mode: KeyMode,
}

impl KeySignature {
    pub const fn new(fifths: i8, mode: KeyMode) -> Result<Self, ScorePartExtractorError> {
        if fifths < MIN_KEY_FIFTHS || fifths > MAX_KEY_FIFTHS {
            return Err(ScorePartExtractorError::InvalidKeyFifths(fifths));
        }
        Ok(Self { fifths, mode })
    }

    pub const fn concert_c_major() -> Self {
        Self {
            fifths: 0,
            mode: KeyMode::Major,
        }
    }

    pub const fn is_enharmonically_equal(self, other: Self) -> bool {
        self.mode as u8 == other.mode as u8
            && self.fifths.rem_euclid(12) == other.fifths.rem_euclid(12)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub const fn new(numerator: u8, denominator: u8) -> Result<Self, ScorePartExtractorError> {
        if numerator == 0 || denominator == 0 || !denominator.is_power_of_two() {
            return Err(ScorePartExtractorError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub const fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarlineKind {
    Single,
    Double,
    RepeatStart,
    RepeatEnd,
    Final,
}

impl BarlineKind {
    pub const fn code(self) -> u8 {
        match self {
            Self::Single => 0,
            Self::Double => 1,
            Self::RepeatStart => 2,
            Self::RepeatEnd => 3,
            Self::Final => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InstrumentFamily {
    Woodwind,
    Brass,
    Percussion,
    Keyboard,
    Vocal,
    Strings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TranspositionPreset {
    ConcertC,
    BbClarinet,
    BbTrumpet,
    BbSopranoSax,
    BbTenorSax,
    BbBassClarinet,
    FHorn,
    FEnglishHorn,
    EbAltoSax,
    EbBaritoneSax,
    EbClarinet,
    AClarinet,
    GAltoFlute,
    DTrumpet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TranspositionRule {
    pub preset: TranspositionPreset,
    pub written_minus_sounding_semitones: i8,
    pub key_fifths_delta: i8,
    pub default_clef: ClefKind,
    pub family: InstrumentFamily,
    pub label_zh: &'static str,
    pub short_label: &'static str,
}

impl TranspositionRule {
    pub const fn for_preset(preset: TranspositionPreset) -> Self {
        match preset {
            TranspositionPreset::ConcertC => Self {
                preset,
                written_minus_sounding_semitones: 0,
                key_fifths_delta: 0,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Strings,
                label_zh: "C 调实音",
                short_label: "C",
            },
            TranspositionPreset::BbClarinet => Self {
                preset,
                written_minus_sounding_semitones: 2,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Woodwind,
                label_zh: "Bb 单簧管",
                short_label: "Bb Cl.",
            },
            TranspositionPreset::BbTrumpet => Self {
                preset,
                written_minus_sounding_semitones: 2,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Brass,
                label_zh: "Bb 小号",
                short_label: "Bb Tpt.",
            },
            TranspositionPreset::BbSopranoSax => Self {
                preset,
                written_minus_sounding_semitones: 2,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Woodwind,
                label_zh: "Bb 高音萨克斯",
                short_label: "Bb Sop. Sax.",
            },
            TranspositionPreset::BbTenorSax => Self {
                preset,
                written_minus_sounding_semitones: 14,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Woodwind,
                label_zh: "Bb 次中音萨克斯",
                short_label: "Bb Ten. Sax.",
            },
            TranspositionPreset::BbBassClarinet => Self {
                preset,
                written_minus_sounding_semitones: 14,
                key_fifths_delta: 2,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Woodwind,
                label_zh: "Bb 低音单簧管",
                short_label: "Bb B. Cl.",
            },
            TranspositionPreset::FHorn => Self {
                preset,
                written_minus_sounding_semitones: 7,
                key_fifths_delta: 1,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Brass,
                label_zh: "F 圆号",
                short_label: "F Hn.",
            },
            TranspositionPreset::FEnglishHorn => Self {
                preset,
                written_minus_sounding_semitones: 7,
                key_fifths_delta: 1,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Woodwind,
                label_zh: "F 英国管",
                short_label: "F E. Hn.",
            },
            TranspositionPreset::EbAltoSax => Self {
                preset,
                written_minus_sounding_semitones: 9,
                key_fifths_delta: 3,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Woodwind,
                label_zh: "Eb 中音萨克斯",
                short_label: "Eb A. Sax.",
            },
            TranspositionPreset::EbBaritoneSax => Self {
                preset,
                written_minus_sounding_semitones: 21,
                key_fifths_delta: 3,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Woodwind,
                label_zh: "Eb 上低音萨克斯",
                short_label: "Eb B. Sax.",
            },
            TranspositionPreset::EbClarinet => Self {
                preset,
                written_minus_sounding_semitones: -3,
                key_fifths_delta: 3,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Woodwind,
                label_zh: "Eb 高音单簧管",
                short_label: "Eb Cl.",
            },
            TranspositionPreset::AClarinet => Self {
                preset,
                written_minus_sounding_semitones: 3,
                key_fifths_delta: -3,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Woodwind,
                label_zh: "A 单簧管",
                short_label: "A Cl.",
            },
            TranspositionPreset::GAltoFlute => Self {
                preset,
                written_minus_sounding_semitones: 5,
                key_fifths_delta: -1,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Woodwind,
                label_zh: "G 中音长笛",
                short_label: "G A. Fl.",
            },
            TranspositionPreset::DTrumpet => Self {
                preset,
                written_minus_sounding_semitones: -2,
                key_fifths_delta: -2,
                default_clef: ClefKind::Treble,
                family: InstrumentFamily::Brass,
                label_zh: "D 小号",
                short_label: "D Tpt.",
            },
        }
    }

    pub const fn custom(
        preset: TranspositionPreset,
        written_minus_sounding_semitones: i8,
        key_fifths_delta: i8,
        default_clef: ClefKind,
        family: InstrumentFamily,
        label_zh: &'static str,
        short_label: &'static str,
    ) -> Self {
        Self {
            preset,
            written_minus_sounding_semitones,
            key_fifths_delta,
            default_clef,
            family,
            label_zh,
            short_label,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScorePartExtractorError {
    EmptyScore,
    PartNotFound(String),
    DuplicatePartId(String),
    InvalidPartId(String),
    InvalidMidiPitch(u8),
    PitchOutOfRange {
        source_pitch: u8,
        semitone_delta: i8,
        computed_pitch: i16,
    },
    InvalidKeyFifths(i8),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidTempoBpm(u16),
    InvalidMinRestBars(u32),
    InvalidFilename(String),
    MeasureOrderInvalid {
        part_id: String,
        prev_bar: u32,
        curr_bar: u32,
    },
}

impl fmt::Display for ScorePartExtractorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyScore => write!(f, "总谱声部列表为空，无法执行分谱提取"),
            Self::PartNotFound(id) => write!(f, "未找到指定声部标识：{}", id),
            Self::DuplicatePartId(id) => write!(f, "存在重复的声部标识：{}", id),
            Self::InvalidPartId(id) => write!(f, "声部标识非法或为空：{}", id),
            Self::InvalidMidiPitch(pitch) => {
                write!(f, "MIDI 音高超出有效范围（0 至 127）：{}", pitch)
            }
            Self::PitchOutOfRange {
                source_pitch,
                semitone_delta,
                computed_pitch,
            } => write!(
                f,
                "移调后音高超出 MIDI 有效范围（原音高 {}，偏移 {} 半音，结果 {}）",
                source_pitch, semitone_delta, computed_pitch
            ),
            Self::InvalidKeyFifths(fifths) => {
                write!(f, "调号五度圈索引超出范围（-7 至 7）：{}", fifths)
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "拍号参数无效：{}/{}", numerator, denominator),
            Self::InvalidTempoBpm(bpm) => {
                write!(f, "曲速参数超出有效范围（20 至 320 BPM）：{}", bpm)
            }
            Self::InvalidMinRestBars(count) => {
                write!(f, "多小节休止最小合并小节数不能小于 2：{}", count)
            }
            Self::InvalidFilename(name) => write!(f, "分谱导出文件名非法：{}", name),
            Self::MeasureOrderInvalid {
                part_id,
                prev_bar,
                curr_bar,
            } => write!(
                f,
                "声部 {} 的小节序号非严格递增：前一小节 {}，当前小节 {}",
                part_id, prev_bar, curr_bar
            ),
        }
    }
}

impl std::error::Error for ScorePartExtractorError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreHeaderMetadata {
    pub title: String,
    pub subtitle: String,
    pub composer: String,
    pub arranger: String,
    pub copyright: String,
    pub tempo_label: String,
    pub quarter_bpm: u16,
}

impl ScoreHeaderMetadata {
    pub fn validate(&self) -> Result<(), ScorePartExtractorError> {
        if !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&self.quarter_bpm) {
            return Err(ScorePartExtractorError::InvalidTempoBpm(self.quarter_bpm));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartHeaderMetadata {
    pub title: String,
    pub subtitle: String,
    pub composer: String,
    pub arranger: String,
    pub copyright: String,
    pub tempo_label: String,
    pub quarter_bpm: u16,
    pub part_id: String,
    pub display_name: String,
    pub short_name: String,
    pub transposition_label: String,
    pub clef: ClefKind,
    pub is_full_score: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehearsalMark {
    pub label: String,
    pub bar_index: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteEvent {
    pub source_note_id: u64,
    pub start_tick: u32,
    pub duration_ticks: u32,
    pub pitch_midi: u8,
    pub is_rest: bool,
    pub tie_start: bool,
    pub tie_stop: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartMeasure {
    pub bar_index: u32,
    pub time_signature: TimeSignature,
    pub key_signature: KeySignature,
    pub tempo_bpm_milli: Option<u32>,
    pub barline_left: BarlineKind,
    pub barline_right: BarlineKind,
    pub rehearsal_mark: Option<String>,
    pub voices: BTreeMap<u8, Vec<NoteEvent>>,
}

impl PartMeasure {
    pub fn is_full_measure_rest(&self) -> bool {
        if self.voices.is_empty() {
            return true;
        }
        self.voices
            .values()
            .flat_map(|events| events.iter())
            .all(|ev| ev.is_rest)
    }

    pub fn has_sounding_notes(&self) -> bool {
        !self.is_full_measure_rest()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScorePartData {
    pub part_id: String,
    pub display_name: String,
    pub short_name: String,
    pub family: InstrumentFamily,
    pub clef: ClefKind,
    pub transposition: TranspositionPreset,
    pub is_concert_pitched: bool,
    pub midi_channel: u8,
    pub include_in_full_score: bool,
    pub include_in_part_batch: bool,
    pub measures: Vec<PartMeasure>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FullScoreInput {
    pub metadata: ScoreHeaderMetadata,
    pub ppq: u32,
    pub parts: Vec<ScorePartData>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MultiMeasureRestRun {
    pub start_bar: u32,
    pub end_bar: u32,
    pub bar_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranspositionAuditEntry {
    pub source_note_id: u64,
    pub bar_index: u32,
    pub sounding_midi: u8,
    pub written_midi: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtractedPartDocument {
    pub header: PartHeaderMetadata,
    pub ppq: u32,
    pub part_order: Vec<String>,
    pub parts: BTreeMap<String, ScorePartData>,
    pub rehearsal_marks: Vec<RehearsalMark>,
    pub rest_runs: BTreeMap<u32, MultiMeasureRestRun>,
    pub consolidated_groups: usize,
    pub consolidated_bars: u32,
    pub transposition_audit: Vec<TranspositionAuditEntry>,
    pub suggested_filename: String,
    pub digest_hex: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtractionOptions {
    pub consolidate_multi_rests: bool,
    pub min_multi_rest_bars: u32,
    pub hide_empty_staves: bool,
    pub transpose_parts_to_written: bool,
    pub record_transposition_audit: bool,
}

impl Default for ExtractionOptions {
    fn default() -> Self {
        Self {
            consolidate_multi_rests: true,
            min_multi_rest_bars: DEFAULT_MIN_MULTI_REST_BARS,
            hide_empty_staves: false,
            transpose_parts_to_written: true,
            record_transposition_audit: true,
        }
    }
}

pub fn sounding_to_written_midi(
    sounding_midi: u8,
    rule: TranspositionRule,
) -> Result<u8, ScorePartExtractorError> {
    if sounding_midi > MAX_MIDI_PITCH {
        return Err(ScorePartExtractorError::InvalidMidiPitch(sounding_midi));
    }
    let delta = rule.written_minus_sounding_semitones;
    let computed = i16::from(sounding_midi) + i16::from(delta);
    if !(0..=i16::from(MAX_MIDI_PITCH)).contains(&computed) {
        return Err(ScorePartExtractorError::PitchOutOfRange {
            source_pitch: sounding_midi,
            semitone_delta: delta,
            computed_pitch: computed,
        });
    }
    Ok(computed as u8)
}

pub fn written_to_sounding_midi(
    written_midi: u8,
    rule: TranspositionRule,
) -> Result<u8, ScorePartExtractorError> {
    if written_midi > MAX_MIDI_PITCH {
        return Err(ScorePartExtractorError::InvalidMidiPitch(written_midi));
    }
    let delta = rule.written_minus_sounding_semitones;
    let computed = i16::from(written_midi) - i16::from(delta);
    if !(0..=i16::from(MAX_MIDI_PITCH)).contains(&computed) {
        return Err(ScorePartExtractorError::PitchOutOfRange {
            source_pitch: written_midi,
            semitone_delta: delta.saturating_neg(),
            computed_pitch: computed,
        });
    }
    Ok(computed as u8)
}

pub fn transpose_key_signature_for_rule(
    concert_key: KeySignature,
    rule: TranspositionRule,
) -> Result<KeySignature, ScorePartExtractorError> {
    if concert_key.fifths < MIN_KEY_FIFTHS || concert_key.fifths > MAX_KEY_FIFTHS {
        return Err(ScorePartExtractorError::InvalidKeyFifths(
            concert_key.fifths,
        ));
    }
    let mut fifths = i16::from(concert_key.fifths) + i16::from(rule.key_fifths_delta);
    while fifths > i16::from(MAX_KEY_FIFTHS) {
        fifths -= 12;
    }
    while fifths < i16::from(MIN_KEY_FIFTHS) {
        fifths += 12;
    }
    Ok(KeySignature {
        fifths: fifths as i8,
        mode: concert_key.mode,
    })
}

pub fn written_to_concert_key_signature(
    written_key: KeySignature,
    rule: TranspositionRule,
) -> Result<KeySignature, ScorePartExtractorError> {
    if written_key.fifths < MIN_KEY_FIFTHS || written_key.fifths > MAX_KEY_FIFTHS {
        return Err(ScorePartExtractorError::InvalidKeyFifths(
            written_key.fifths,
        ));
    }
    let mut fifths = i16::from(written_key.fifths) - i16::from(rule.key_fifths_delta);
    while fifths > i16::from(MAX_KEY_FIFTHS) {
        fifths -= 12;
    }
    while fifths < i16::from(MIN_KEY_FIFTHS) {
        fifths += 12;
    }
    Ok(KeySignature {
        fifths: fifths as i8,
        mode: written_key.mode,
    })
}

pub fn is_valid_part_id(part_id: &str) -> bool {
    let trimmed = part_id.trim();
    !trimmed.is_empty() && trimmed == part_id
}

fn is_windows_reserved_stem(upper: &str) -> bool {
    matches!(
        upper,
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub fn sanitize_part_filename(raw: &str) -> Result<String, ScorePartExtractorError> {
    let mut out = String::new();
    let mut prev_underscore = false;
    for ch in raw.trim().chars() {
        let forbidden = matches!(
            ch,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
        ) || ch.is_control();
        if forbidden || ch.is_whitespace() {
            if !prev_underscore && !out.is_empty() {
                out.push('_');
                prev_underscore = true;
            }
        } else {
            out.push(ch);
            prev_underscore = false;
        }
    }
    while out.ends_with('.') || out.ends_with('_') {
        out.pop();
    }
    while out.starts_with('.') || out.starts_with('_') {
        out.remove(0);
    }
    let cleaned = out.replace("..", "_");
    if cleaned.is_empty() {
        return Err(ScorePartExtractorError::InvalidFilename(raw.to_string()));
    }
    let stem_upper = match cleaned.split('.').next() {
        Some(stem) => stem.to_ascii_uppercase(),
        None => cleaned.to_ascii_uppercase(),
    };
    if is_windows_reserved_stem(&stem_upper) {
        Ok(format!("part_{}", cleaned))
    } else {
        Ok(cleaned)
    }
}

fn validate_options(options: ExtractionOptions) -> Result<(), ScorePartExtractorError> {
    if options.min_multi_rest_bars < DEFAULT_MIN_MULTI_REST_BARS {
        return Err(ScorePartExtractorError::InvalidMinRestBars(
            options.min_multi_rest_bars,
        ));
    }
    Ok(())
}

fn validate_score_input(score: &FullScoreInput) -> Result<(), ScorePartExtractorError> {
    score.metadata.validate()?;
    if score.parts.is_empty() {
        return Err(ScorePartExtractorError::EmptyScore);
    }
    let mut seen_ids = BTreeSet::new();
    for part in &score.parts {
        if !is_valid_part_id(&part.part_id) {
            return Err(ScorePartExtractorError::InvalidPartId(part.part_id.clone()));
        }
        if !seen_ids.insert(part.part_id.as_str()) {
            return Err(ScorePartExtractorError::DuplicatePartId(
                part.part_id.clone(),
            ));
        }
        let mut prev_bar: Option<u32> = None;
        for measure in &part.measures {
            if let Some(prev) = prev_bar
                && measure.bar_index <= prev
            {
                return Err(ScorePartExtractorError::MeasureOrderInvalid {
                    part_id: part.part_id.clone(),
                    prev_bar: prev,
                    curr_bar: measure.bar_index,
                });
            }
            prev_bar = Some(measure.bar_index);
            if measure.key_signature.fifths < MIN_KEY_FIFTHS
                || measure.key_signature.fifths > MAX_KEY_FIFTHS
            {
                return Err(ScorePartExtractorError::InvalidKeyFifths(
                    measure.key_signature.fifths,
                ));
            }
            if measure.time_signature.numerator == 0
                || measure.time_signature.denominator == 0
                || !measure.time_signature.denominator.is_power_of_two()
            {
                return Err(ScorePartExtractorError::InvalidTimeSignature {
                    numerator: measure.time_signature.numerator,
                    denominator: measure.time_signature.denominator,
                });
            }
            for events in measure.voices.values() {
                for ev in events {
                    if !ev.is_rest && ev.pitch_midi > MAX_MIDI_PITCH {
                        return Err(ScorePartExtractorError::InvalidMidiPitch(ev.pitch_midi));
                    }
                }
            }
        }
    }
    Ok(())
}

fn can_continue_rest_run(prev: &PartMeasure, curr: &PartMeasure) -> bool {
    prev.barline_right == BarlineKind::Single
        && curr.barline_left == BarlineKind::Single
        && prev.time_signature == curr.time_signature
        && prev.key_signature == curr.key_signature
        && curr.tempo_bpm_milli.is_none()
        && curr.rehearsal_mark.is_none()
        && curr.is_full_measure_rest()
}

fn consolidate_measure_rests(
    measures: &[PartMeasure],
    min_multi_rest_bars: u32,
) -> (
    Vec<PartMeasure>,
    BTreeMap<u32, MultiMeasureRestRun>,
    usize,
    u32,
) {
    let mut output = Vec::new();
    let mut rest_runs = BTreeMap::new();
    let mut consolidated_groups = 0usize;
    let mut consolidated_bars = 0u32;

    let mut idx = 0usize;
    while idx < measures.len() {
        let first = &measures[idx];
        if !first.is_full_measure_rest() {
            output.push(first.clone());
            idx += 1;
            continue;
        }
        let mut end = idx + 1;
        while end < measures.len() && can_continue_rest_run(&measures[end - 1], &measures[end]) {
            end += 1;
        }
        let run_len = (end - idx) as u32;
        if run_len >= min_multi_rest_bars {
            let mut folded = first.clone();
            folded.barline_right = measures[end - 1].barline_right;
            let run = MultiMeasureRestRun {
                start_bar: first.bar_index,
                end_bar: measures[end - 1].bar_index,
                bar_count: run_len,
            };
            rest_runs.insert(first.bar_index, run);
            consolidated_groups += 1;
            consolidated_bars += run_len;
            output.push(folded);
        } else {
            output.push(first.clone());
        }
        idx = end;
    }

    (output, rest_runs, consolidated_groups, consolidated_bars)
}

fn transpose_part_data(
    source: &ScorePartData,
    rule: TranspositionRule,
    record_audit: bool,
) -> Result<(ScorePartData, Vec<TranspositionAuditEntry>), ScorePartExtractorError> {
    let mut transposed_measures = Vec::with_capacity(source.measures.len());
    let mut audit = Vec::new();

    for measure in &source.measures {
        let written_key = transpose_key_signature_for_rule(measure.key_signature, rule)?;
        let mut new_voices = BTreeMap::new();
        for (&voice_id, events) in &measure.voices {
            let mut new_events = Vec::with_capacity(events.len());
            for ev in events {
                if ev.is_rest {
                    new_events.push(ev.clone());
                } else {
                    let written_midi = sounding_to_written_midi(ev.pitch_midi, rule)?;
                    if record_audit {
                        audit.push(TranspositionAuditEntry {
                            source_note_id: ev.source_note_id,
                            bar_index: measure.bar_index,
                            sounding_midi: ev.pitch_midi,
                            written_midi,
                        });
                    }
                    let mut updated = ev.clone();
                    updated.pitch_midi = written_midi;
                    new_events.push(updated);
                }
            }
            new_voices.insert(voice_id, new_events);
        }

        transposed_measures.push(PartMeasure {
            bar_index: measure.bar_index,
            time_signature: measure.time_signature,
            key_signature: written_key,
            tempo_bpm_milli: measure.tempo_bpm_milli,
            barline_left: measure.barline_left,
            barline_right: measure.barline_right,
            rehearsal_mark: measure.rehearsal_mark.clone(),
            voices: new_voices,
        });
    }

    let part = ScorePartData {
        part_id: source.part_id.clone(),
        display_name: source.display_name.clone(),
        short_name: source.short_name.clone(),
        family: source.family,
        clef: source.clef,
        transposition: source.transposition,
        is_concert_pitched: false,
        midi_channel: source.midi_channel,
        include_in_full_score: source.include_in_full_score,
        include_in_part_batch: source.include_in_part_batch,
        measures: transposed_measures,
    };

    Ok((part, audit))
}

fn collect_rehearsal_marks(parts: &BTreeMap<String, ScorePartData>) -> Vec<RehearsalMark> {
    let mut by_bar: BTreeMap<u32, String> = BTreeMap::new();
    for part in parts.values() {
        for measure in &part.measures {
            if let Some(mark) = &measure.rehearsal_mark {
                by_bar
                    .entry(measure.bar_index)
                    .or_insert_with(|| mark.clone());
            }
        }
    }
    by_bar
        .into_iter()
        .map(|(bar_index, label)| RehearsalMark { label, bar_index })
        .collect()
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    const FNV_PRIME: u64 = 0x100000001b3;
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn compute_extracted_digest_hex(doc: &ExtractedPartDocument) -> String {
    let mut hash: u64 = 0xcbf29ce484222325;
    fnv1a_update(&mut hash, doc.header.title.as_bytes());
    fnv1a_update(&mut hash, &[0xff]);
    fnv1a_update(&mut hash, doc.header.part_id.as_bytes());
    fnv1a_update(&mut hash, &[0xff]);
    fnv1a_update(&mut hash, &doc.header.quarter_bpm.to_le_bytes());
    fnv1a_update(&mut hash, &doc.ppq.to_le_bytes());
    fnv1a_update(&mut hash, &[u8::from(doc.header.is_full_score)]);
    for pid in &doc.part_order {
        fnv1a_update(&mut hash, pid.as_bytes());
        fnv1a_update(&mut hash, &[0xfe]);
        if let Some(part) = doc.parts.get(pid) {
            fnv1a_update(&mut hash, &[u8::from(part.is_concert_pitched)]);
            fnv1a_update(&mut hash, part.clef.code().as_bytes());
            for m in &part.measures {
                fnv1a_update(&mut hash, &m.bar_index.to_le_bytes());
                fnv1a_update(&mut hash, &[m.time_signature.numerator]);
                fnv1a_update(&mut hash, &[m.time_signature.denominator]);
                fnv1a_update(&mut hash, &[m.key_signature.fifths as u8]);
                fnv1a_update(&mut hash, &[m.barline_left.code(), m.barline_right.code()]);
                if let Some(bpm_milli) = m.tempo_bpm_milli {
                    fnv1a_update(&mut hash, &[1]);
                    fnv1a_update(&mut hash, &bpm_milli.to_le_bytes());
                } else {
                    fnv1a_update(&mut hash, &[0]);
                }
                if let Some(mark) = &m.rehearsal_mark {
                    fnv1a_update(&mut hash, &[1]);
                    fnv1a_update(&mut hash, mark.as_bytes());
                } else {
                    fnv1a_update(&mut hash, &[0]);
                }
                for (&vid, events) in &m.voices {
                    fnv1a_update(&mut hash, &[vid]);
                    for ev in events {
                        fnv1a_update(&mut hash, &ev.source_note_id.to_le_bytes());
                        fnv1a_update(&mut hash, &ev.start_tick.to_le_bytes());
                        fnv1a_update(&mut hash, &ev.duration_ticks.to_le_bytes());
                        fnv1a_update(&mut hash, &[ev.pitch_midi]);
                        fnv1a_update(
                            &mut hash,
                            &[
                                u8::from(ev.is_rest),
                                u8::from(ev.tie_start),
                                u8::from(ev.tie_stop),
                            ],
                        );
                    }
                }
            }
        }
    }
    for (&bar, run) in &doc.rest_runs {
        fnv1a_update(&mut hash, &bar.to_le_bytes());
        fnv1a_update(&mut hash, &run.start_bar.to_le_bytes());
        fnv1a_update(&mut hash, &run.end_bar.to_le_bytes());
        fnv1a_update(&mut hash, &run.bar_count.to_le_bytes());
    }
    format!("{:016x}", hash)
}

pub fn extract_full_score(
    score: &FullScoreInput,
    options: ExtractionOptions,
) -> Result<ExtractedPartDocument, ScorePartExtractorError> {
    validate_options(options)?;
    validate_score_input(score)?;

    let mut part_order = Vec::new();
    let mut parts = BTreeMap::new();
    let mut transposition_audit = Vec::new();

    for source_part in &score.parts {
        if !source_part.include_in_full_score {
            continue;
        }
        if options.hide_empty_staves
            && source_part
                .measures
                .iter()
                .all(PartMeasure::is_full_measure_rest)
        {
            continue;
        }
        let rule = TranspositionRule::for_preset(source_part.transposition);
        let part = if options.transpose_parts_to_written
            && source_part.is_concert_pitched
            && rule.written_minus_sounding_semitones != 0
        {
            let (transposed, mut part_audit) =
                transpose_part_data(source_part, rule, options.record_transposition_audit)?;
            transposition_audit.append(&mut part_audit);
            transposed
        } else {
            source_part.clone()
        };
        part_order.push(part.part_id.clone());
        parts.insert(part.part_id.clone(), part);
    }

    if parts.is_empty() {
        return Err(ScorePartExtractorError::EmptyScore);
    }

    let rehearsal_marks = collect_rehearsal_marks(&parts);
    let suggested_filename = format!(
        "{}_full_score",
        sanitize_part_filename(&score.metadata.title)?
    );

    let mut doc = ExtractedPartDocument {
        header: PartHeaderMetadata {
            title: score.metadata.title.clone(),
            subtitle: score.metadata.subtitle.clone(),
            composer: score.metadata.composer.clone(),
            arranger: score.metadata.arranger.clone(),
            copyright: score.metadata.copyright.clone(),
            tempo_label: score.metadata.tempo_label.clone(),
            quarter_bpm: score.metadata.quarter_bpm,
            part_id: String::from("full_score"),
            display_name: String::from("总谱"),
            short_name: String::from("总谱"),
            transposition_label: if options.transpose_parts_to_written {
                String::from("移调记谱总谱")
            } else {
                String::from("实音总谱")
            },
            clef: ClefKind::Treble,
            is_full_score: true,
        },
        ppq: score.ppq,
        part_order,
        parts,
        rehearsal_marks,
        rest_runs: BTreeMap::new(),
        consolidated_groups: 0,
        consolidated_bars: 0,
        transposition_audit,
        suggested_filename,
        digest_hex: String::new(),
    };
    doc.digest_hex = compute_extracted_digest_hex(&doc);
    Ok(doc)
}

pub fn extract_single_part(
    score: &FullScoreInput,
    part_id: &str,
    options: ExtractionOptions,
) -> Result<ExtractedPartDocument, ScorePartExtractorError> {
    validate_options(options)?;
    validate_score_input(score)?;

    let Some(source_part) = score.parts.iter().find(|p| p.part_id == part_id) else {
        return Err(ScorePartExtractorError::PartNotFound(part_id.to_string()));
    };

    let rule = TranspositionRule::for_preset(source_part.transposition);
    let (mut part, transposition_audit) = if options.transpose_parts_to_written
        && source_part.is_concert_pitched
        && rule.written_minus_sounding_semitones != 0
    {
        transpose_part_data(source_part, rule, options.record_transposition_audit)?
    } else {
        (source_part.clone(), Vec::new())
    };

    let (measures, rest_runs, consolidated_groups, consolidated_bars) =
        if options.consolidate_multi_rests {
            consolidate_measure_rests(&part.measures, options.min_multi_rest_bars)
        } else {
            (part.measures.clone(), BTreeMap::new(), 0, 0)
        };
    part.measures = measures;

    let mut parts = BTreeMap::new();
    let part_order = vec![part.part_id.clone()];
    parts.insert(part.part_id.clone(), part);

    let rehearsal_marks = collect_rehearsal_marks(&parts);
    let safe_title = sanitize_part_filename(&score.metadata.title)?;
    let safe_part = sanitize_part_filename(&source_part.part_id)?;
    let suggested_filename = format!("{}_{}", safe_title, safe_part);

    let mut doc = ExtractedPartDocument {
        header: PartHeaderMetadata {
            title: score.metadata.title.clone(),
            subtitle: score.metadata.subtitle.clone(),
            composer: score.metadata.composer.clone(),
            arranger: score.metadata.arranger.clone(),
            copyright: score.metadata.copyright.clone(),
            tempo_label: score.metadata.tempo_label.clone(),
            quarter_bpm: score.metadata.quarter_bpm,
            part_id: source_part.part_id.clone(),
            display_name: source_part.display_name.clone(),
            short_name: source_part.short_name.clone(),
            transposition_label: rule.label_zh.to_string(),
            clef: source_part.clef,
            is_full_score: false,
        },
        ppq: score.ppq,
        part_order,
        parts,
        rehearsal_marks,
        rest_runs,
        consolidated_groups,
        consolidated_bars,
        transposition_audit,
        suggested_filename,
        digest_hex: String::new(),
    };
    doc.digest_hex = compute_extracted_digest_hex(&doc);
    Ok(doc)
}

pub fn extract_batch_parts(
    score: &FullScoreInput,
    options: ExtractionOptions,
) -> Result<Vec<ExtractedPartDocument>, ScorePartExtractorError> {
    validate_options(options)?;
    validate_score_input(score)?;

    let mut results = Vec::new();
    for part in &score.parts {
        if !part.include_in_part_batch {
            continue;
        }
        results.push(extract_single_part(score, &part.part_id, options)?);
    }
    Ok(results)
}

#[cfg(test)]
mod tests;
