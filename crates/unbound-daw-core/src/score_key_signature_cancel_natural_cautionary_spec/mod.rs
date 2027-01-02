use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyClefKind {
    Treble,
    Bass,
    Alto,
    Tenor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyAccidentalKind {
    Flat,
    Sharp,
    Natural,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LetterPitch {
    C,
    D,
    E,
    F,
    G,
    A,
    B,
}

impl LetterPitch {
    fn sharp_order() -> [LetterPitch; 7] {
        [
            LetterPitch::F,
            LetterPitch::C,
            LetterPitch::G,
            LetterPitch::D,
            LetterPitch::A,
            LetterPitch::E,
            LetterPitch::B,
        ]
    }

    fn flat_order() -> [LetterPitch; 7] {
        [
            LetterPitch::B,
            LetterPitch::E,
            LetterPitch::A,
            LetterPitch::D,
            LetterPitch::G,
            LetterPitch::C,
            LetterPitch::F,
        ]
    }

    pub fn staff_step(self, clef: KeyClefKind, kind: KeyAccidentalKind, fifth_index: u8) -> i8 {
        let is_flat = kind == KeyAccidentalKind::Flat;
        let treble_sharp = [8, 5, 9, 6, 3, 7, 4];
        let treble_flat = [4, 7, 3, 6, 2, 5, 1];
        let bass_sharp = [6, 3, 7, 4, 1, 5, 2];
        let bass_flat = [2, 5, 1, 4, 0, 3, -1];
        let alto_sharp = [7, 4, 8, 5, 2, 6, 3];
        let alto_flat = [3, 6, 2, 5, 1, 4, 0];
        let tenor_sharp = [2, 6, 3, 7, 4, 8, 5];
        let tenor_flat = [5, 8, 4, 7, 3, 6, 2];
        let idx = usize::from(fifth_index.min(6));
        match (clef, is_flat) {
            (KeyClefKind::Treble, false) => treble_sharp[idx],
            (KeyClefKind::Treble, true) => treble_flat[idx],
            (KeyClefKind::Bass, false) => bass_sharp[idx],
            (KeyClefKind::Bass, true) => bass_flat[idx],
            (KeyClefKind::Alto, false) => alto_sharp[idx],
            (KeyClefKind::Alto, true) => alto_flat[idx],
            (KeyClefKind::Tenor, false) => tenor_sharp[idx],
            (KeyClefKind::Tenor, true) => tenor_flat[idx],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeyChangeStyle {
    TraditionalCancelThenNew,
    PartialCancelThenNew,
    ModernNoCancelOnSameKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarlineKind {
    Single,
    Double,
    RepeatEnd,
    Final,
}

#[derive(Debug, Clone, PartialEq)]
pub enum KeySignatureSpecError {
    InvalidFifths(i8),
    InvalidSpacingUnit(String),
    InvalidCourtesyScale(f64),
    DuplicateMeasureChange(u32),
    SystemWidthExceeded { required_sp: f64, limit_sp: f64 },
}

impl fmt::Display for KeySignatureSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KeySignatureSpecError::InvalidFifths(v) => {
                write!(f, "调号五度圈索引超出有效范围 -7..=7，当前值：{v}")
            }
            KeySignatureSpecError::InvalidSpacingUnit(name) => {
                write!(f, "间距参数无效，必须为正有限数值：{name}")
            }
            KeySignatureSpecError::InvalidCourtesyScale(scale) => {
                write!(f, "预警调号缩放比例必须位于 0.5..=1.0，当前值：{scale}")
            }
            KeySignatureSpecError::DuplicateMeasureChange(measure) => {
                write!(f, "第 {measure} 小节已存在调号变更记录，禁止重复注册")
            }
            KeySignatureSpecError::SystemWidthExceeded {
                required_sp,
                limit_sp,
            } => {
                write!(
                    f,
                    "调号排版总宽度 {required_sp:.2} sp 超出系统可用上限 {limit_sp:.2} sp"
                )
            }
        }
    }
}

impl std::error::Error for KeySignatureSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeySignature {
    fifths: i8,
}

impl KeySignature {
    pub fn new(fifths: i8) -> Result<Self, KeySignatureSpecError> {
        if !(-7..=7).contains(&fifths) {
            return Err(KeySignatureSpecError::InvalidFifths(fifths));
        }
        Ok(Self { fifths })
    }

    pub fn open() -> Self {
        Self { fifths: 0 }
    }

    pub fn fifths(self) -> i8 {
        self.fifths
    }

    pub fn accidental_kind(self) -> Option<KeyAccidentalKind> {
        if self.fifths > 0 {
            Some(KeyAccidentalKind::Sharp)
        } else if self.fifths < 0 {
            Some(KeyAccidentalKind::Flat)
        } else {
            None
        }
    }

    pub fn accidental_count(self) -> u8 {
        self.fifths.unsigned_abs()
    }

    pub fn is_sharp(self) -> bool {
        self.fifths > 0
    }

    pub fn is_flat(self) -> bool {
        self.fifths < 0
    }

    pub fn is_open(self) -> bool {
        self.fifths == 0
    }

    pub fn letters(self) -> Vec<LetterPitch> {
        let count = usize::from(self.accidental_count());
        if self.fifths > 0 {
            LetterPitch::sharp_order()[..count].to_vec()
        } else if self.fifths < 0 {
            LetterPitch::flat_order()[..count].to_vec()
        } else {
            Vec::new()
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeySignatureSpacingConfig {
    pub accidental_advance_sp: f64,
    pub same_group_gap_sp: f64,
    pub natural_to_new_gap_sp: f64,
    pub barline_to_cautionary_gap_sp: f64,
    pub cautionary_to_system_end_gap_sp: f64,
    pub clef_to_key_gap_sp: f64,
    pub key_to_first_note_gap_sp: f64,
    pub courtesy_scale: f64,
}

impl KeySignatureSpacingConfig {
    pub fn standard() -> Self {
        Self {
            accidental_advance_sp: 1.0,
            same_group_gap_sp: 0.15,
            natural_to_new_gap_sp: 0.55,
            barline_to_cautionary_gap_sp: 0.65,
            cautionary_to_system_end_gap_sp: 0.5,
            clef_to_key_gap_sp: 0.75,
            key_to_first_note_gap_sp: 1.2,
            courtesy_scale: 0.92,
        }
    }

    pub fn validate(&self) -> Result<(), KeySignatureSpecError> {
        let fields = [
            ("accidental_advance_sp", self.accidental_advance_sp),
            ("same_group_gap_sp", self.same_group_gap_sp),
            ("natural_to_new_gap_sp", self.natural_to_new_gap_sp),
            (
                "barline_to_cautionary_gap_sp",
                self.barline_to_cautionary_gap_sp,
            ),
            (
                "cautionary_to_system_end_gap_sp",
                self.cautionary_to_system_end_gap_sp,
            ),
            ("clef_to_key_gap_sp", self.clef_to_key_gap_sp),
            ("key_to_first_note_gap_sp", self.key_to_first_note_gap_sp),
        ];
        for (name, val) in fields {
            if !val.is_finite() || val < 0.0 {
                return Err(KeySignatureSpecError::InvalidSpacingUnit(name.to_string()));
            }
        }
        if !self.accidental_advance_sp.is_finite() || self.accidental_advance_sp <= 0.0 {
            return Err(KeySignatureSpecError::InvalidSpacingUnit(
                "accidental_advance_sp".to_string(),
            ));
        }
        if !self.courtesy_scale.is_finite() || !(0.5..=1.0).contains(&self.courtesy_scale) {
            return Err(KeySignatureSpecError::InvalidCourtesyScale(
                self.courtesy_scale,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyChangeContext {
    pub measure_index: u32,
    pub is_system_break: bool,
    pub is_piece_start: bool,
    pub barline_before: BarlineKind,
    pub hide_cautionary_override: bool,
    pub max_reserved_width_sp: Option<f64>,
}

impl KeyChangeContext {
    pub fn inline(measure_index: u32) -> Self {
        Self {
            measure_index,
            is_system_break: false,
            is_piece_start: false,
            barline_before: BarlineKind::Double,
            hide_cautionary_override: false,
            max_reserved_width_sp: None,
        }
    }

    pub fn cross_line(measure_index: u32) -> Self {
        Self {
            measure_index,
            is_system_break: true,
            is_piece_start: false,
            barline_before: BarlineKind::Double,
            hide_cautionary_override: false,
            max_reserved_width_sp: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccidentalGlyph {
    pub letter: LetterPitch,
    pub kind: KeyAccidentalKind,
    pub staff_step: i8,
    pub is_courtesy_natural: bool,
    pub x_offset_sp: f64,
    pub order_index: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyChangeGlyphSequence {
    pub naturals: Vec<AccidentalGlyph>,
    pub new_accidentals: Vec<AccidentalGlyph>,
    pub natural_to_new_gap_sp: f64,
    pub total_width_sp: f64,
}

impl KeyChangeGlyphSequence {
    pub fn is_empty(&self) -> bool {
        self.naturals.is_empty() && self.new_accidentals.is_empty()
    }

    pub fn glyph_count(&self) -> usize {
        self.naturals.len() + self.new_accidentals.len()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CautionaryKeyPlacement {
    pub show_end_of_system_cautionary: bool,
    pub show_start_of_next_system_key: bool,
    pub cautionary_barline: BarlineKind,
    pub end_of_system_sequence: Option<KeyChangeGlyphSequence>,
    pub next_system_sequence: KeyChangeGlyphSequence,
    pub end_of_system_reserved_sp: f64,
    pub next_system_reserved_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyChangeLayoutReport {
    pub measure_index: u32,
    pub from: KeySignature,
    pub to: KeySignature,
    pub clef: KeyClefKind,
    pub style: KeyChangeStyle,
    pub is_cross_line: bool,
    pub placement: CautionaryKeyPlacement,
    pub diagnostics: BTreeSet<String>,
}

fn build_glyph_sequence(
    naturals_spec: &[(LetterPitch, KeyAccidentalKind, u8)],
    new_spec: &[(LetterPitch, KeyAccidentalKind, u8)],
    clef: KeyClefKind,
    spacing: &KeySignatureSpacingConfig,
    scale: f64,
) -> KeyChangeGlyphSequence {
    let mut cursor_x = 0.0;
    let mut naturals = Vec::with_capacity(naturals_spec.len());
    let mut order: u8 = 0;

    for (idx, &(letter, prev_kind, fifth_idx)) in naturals_spec.iter().enumerate() {
        let step = letter.staff_step(clef, prev_kind, fifth_idx);
        naturals.push(AccidentalGlyph {
            letter,
            kind: KeyAccidentalKind::Natural,
            staff_step: step,
            is_courtesy_natural: true,
            x_offset_sp: cursor_x,
            order_index: order,
        });
        order = order.saturating_add(1);
        cursor_x += spacing.accidental_advance_sp * scale;
        if idx + 1 < naturals_spec.len() {
            cursor_x += spacing.same_group_gap_sp * scale;
        }
    }

    let gap = if !naturals.is_empty() && !new_spec.is_empty() {
        spacing.natural_to_new_gap_sp * scale
    } else {
        0.0
    };
    cursor_x += gap;

    let mut new_accidentals = Vec::with_capacity(new_spec.len());
    for (idx, &(letter, kind, fifth_idx)) in new_spec.iter().enumerate() {
        let step = letter.staff_step(clef, kind, fifth_idx);
        new_accidentals.push(AccidentalGlyph {
            letter,
            kind,
            staff_step: step,
            is_courtesy_natural: false,
            x_offset_sp: cursor_x,
            order_index: order,
        });
        order = order.saturating_add(1);
        cursor_x += spacing.accidental_advance_sp * scale;
        if idx + 1 < new_spec.len() {
            cursor_x += spacing.same_group_gap_sp * scale;
        }
    }

    KeyChangeGlyphSequence {
        naturals,
        new_accidentals,
        natural_to_new_gap_sp: gap,
        total_width_sp: cursor_x,
    }
}

fn compute_cancellation_specs(
    from: KeySignature,
    to: KeySignature,
    style: KeyChangeStyle,
) -> (
    Vec<(LetterPitch, KeyAccidentalKind, u8)>,
    Vec<(LetterPitch, KeyAccidentalKind, u8)>,
) {
    if from == to {
        return (Vec::new(), Vec::new());
    }

    let old_letters = from.letters();
    let new_letters = to.letters();
    let old_kind = from.accidental_kind();
    let new_kind = to.accidental_kind();

    let old_full: Vec<(LetterPitch, KeyAccidentalKind, u8)> = match old_kind {
        Some(k) => old_letters
            .iter()
            .enumerate()
            .map(|(i, &l)| (l, k, i as u8))
            .collect(),
        None => Vec::new(),
    };
    let new_full: Vec<(LetterPitch, KeyAccidentalKind, u8)> = match new_kind {
        Some(k) => new_letters
            .iter()
            .enumerate()
            .map(|(i, &l)| (l, k, i as u8))
            .collect(),
        None => Vec::new(),
    };

    if to.is_open() {
        return (old_full, Vec::new());
    }
    if from.is_open() {
        return (Vec::new(), new_full);
    }

    if old_kind != new_kind {
        return (old_full, new_full);
    }

    let old_count = old_full.len();
    let new_count = new_full.len();
    if new_count > old_count {
        return (Vec::new(), new_full);
    }

    match style {
        KeyChangeStyle::TraditionalCancelThenNew => (old_full, new_full),
        KeyChangeStyle::PartialCancelThenNew => (old_full[new_count..].to_vec(), new_full),
        KeyChangeStyle::ModernNoCancelOnSameKind => (old_full[new_count..].to_vec(), new_full),
    }
}

pub fn plan_key_signature_change(
    from: KeySignature,
    to: KeySignature,
    clef: KeyClefKind,
    style: KeyChangeStyle,
    context: &KeyChangeContext,
    spacing: &KeySignatureSpacingConfig,
) -> Result<KeyChangeLayoutReport, KeySignatureSpecError> {
    spacing.validate()?;

    let mut diagnostics = BTreeSet::new();
    let same_key = from == to;

    let (inline_naturals, inline_new) = if context.is_piece_start {
        let new_full = match to.accidental_kind() {
            Some(k) => to
                .letters()
                .iter()
                .enumerate()
                .map(|(i, &l)| (l, k, i as u8))
                .collect(),
            None => Vec::new(),
        };
        (Vec::new(), new_full)
    } else if same_key {
        diagnostics.insert("前后调号相同，仅在跨行时于行首重申当前调号".to_string());
        (Vec::new(), Vec::new())
    } else {
        compute_cancellation_specs(from, to, style)
    };

    let cross_line = context.is_system_break && !context.is_piece_start;
    let suppress_cautionary = context.hide_cautionary_override
        || context.barline_before == BarlineKind::Final
        || same_key;

    let show_end_cautionary = cross_line && !suppress_cautionary;
    let cautionary_barline = if show_end_cautionary {
        match context.barline_before {
            BarlineKind::RepeatEnd => BarlineKind::RepeatEnd,
            BarlineKind::Final => BarlineKind::Final,
            _ => BarlineKind::Double,
        }
    } else {
        context.barline_before
    };

    if cross_line && context.barline_before == BarlineKind::Final {
        diagnostics.insert("终止小节线后不绘制跨行预警调号".to_string());
    }
    if cross_line && context.hide_cautionary_override {
        diagnostics.insert("已手动抑制行末预警调号".to_string());
    }
    if style == KeyChangeStyle::ModernNoCancelOnSameKind
        && !same_key
        && from.accidental_kind() == to.accidental_kind()
        && to.accidental_count() < from.accidental_count()
    {
        diagnostics.insert("同向减少调号：仅对被移除升降号执行还原".to_string());
    }

    let end_of_system_sequence = if show_end_cautionary {
        Some(build_glyph_sequence(
            &inline_naturals,
            &inline_new,
            clef,
            spacing,
            spacing.courtesy_scale,
        ))
    } else {
        None
    };

    let next_system_new: Vec<(LetterPitch, KeyAccidentalKind, u8)> = match to.accidental_kind() {
        Some(k) => to
            .letters()
            .iter()
            .enumerate()
            .map(|(i, &l)| (l, k, i as u8))
            .collect(),
        None => Vec::new(),
    };

    let next_system_sequence = if cross_line {
        build_glyph_sequence(&[], &next_system_new, clef, spacing, 1.0)
    } else {
        build_glyph_sequence(&inline_naturals, &inline_new, clef, spacing, 1.0)
    };

    let end_of_system_reserved_sp = match &end_of_system_sequence {
        Some(seq) if !seq.is_empty() => {
            spacing.barline_to_cautionary_gap_sp
                + seq.total_width_sp
                + spacing.cautionary_to_system_end_gap_sp
        }
        _ => 0.0,
    };

    let next_system_reserved_sp = if next_system_sequence.is_empty() {
        0.0
    } else {
        spacing.clef_to_key_gap_sp
            + next_system_sequence.total_width_sp
            + spacing.key_to_first_note_gap_sp
    };

    if let Some(limit_sp) = context.max_reserved_width_sp {
        let required_sp = if show_end_cautionary {
            end_of_system_reserved_sp
        } else {
            next_system_reserved_sp
        };
        if required_sp > limit_sp {
            return Err(KeySignatureSpecError::SystemWidthExceeded {
                required_sp,
                limit_sp,
            });
        }
    }

    Ok(KeyChangeLayoutReport {
        measure_index: context.measure_index,
        from,
        to,
        clef,
        style,
        is_cross_line: cross_line,
        placement: CautionaryKeyPlacement {
            show_end_of_system_cautionary: show_end_cautionary,
            show_start_of_next_system_key: true,
            cautionary_barline,
            end_of_system_sequence,
            next_system_sequence,
            end_of_system_reserved_sp,
            next_system_reserved_sp,
        },
        diagnostics,
    })
}

#[derive(Debug, Clone, Default)]
pub struct KeyChangeRegistry {
    entries: BTreeMap<u32, KeyChangeLayoutReport>,
}

impl KeyChangeRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, report: KeyChangeLayoutReport) -> Result<(), KeySignatureSpecError> {
        if self.entries.contains_key(&report.measure_index) {
            return Err(KeySignatureSpecError::DuplicateMeasureChange(
                report.measure_index,
            ));
        }
        self.entries.insert(report.measure_index, report);
        Ok(())
    }

    pub fn get(&self, measure_index: u32) -> Option<&KeyChangeLayoutReport> {
        self.entries.get(&measure_index)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn effective_key_at(&self, measure_index: u32, fallback: KeySignature) -> KeySignature {
        self.entries
            .range(..=measure_index)
            .next_back()
            .map(|(_, report)| report.to)
            .unwrap_or(fallback)
    }
}

#[cfg(test)]
mod tests;
