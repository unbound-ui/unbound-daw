use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectSp {
    pub x_sp: f64,
    pub y_sp: f64,
    pub width_sp: f64,
    pub height_sp: f64,
}

impl RectSp {
    pub fn new(x_sp: f64, y_sp: f64, width_sp: f64, height_sp: f64) -> Self {
        Self {
            x_sp,
            y_sp,
            width_sp: width_sp.max(0.0),
            height_sp: height_sp.max(0.0),
        }
    }
    pub fn right_sp(&self) -> f64 {
        self.x_sp + self.width_sp
    }
    pub fn bottom_sp(&self) -> f64 {
        self.y_sp + self.height_sp
    }
    pub fn center_x_sp(&self) -> f64 {
        self.x_sp + self.width_sp * 0.5
    }
    pub fn translate(&self, dx: f64, dy: f64) -> Self {
        Self::new(
            self.x_sp + dx,
            self.y_sp + dy,
            self.width_sp,
            self.height_sp,
        )
    }
    pub fn intersects(&self, o: &Self) -> bool {
        let ox = (self.right_sp().min(o.right_sp()) - self.x_sp.max(o.x_sp)).max(0.0);
        let oy = (self.bottom_sp().min(o.bottom_sp()) - self.y_sp.max(o.y_sp)).max(0.0);
        ox * oy > 1.0e-9
    }
    pub fn horizontal_gap_sp(&self, right: &Self) -> f64 {
        right.x_sp - self.right_sp()
    }
    pub fn union_with(&self, o: &Self) -> Self {
        let (x0, y0) = (self.x_sp.min(o.x_sp), self.y_sp.min(o.y_sp));
        Self::new(
            x0,
            y0,
            self.right_sp().max(o.right_sp()) - x0,
            self.bottom_sp().max(o.bottom_sp()) - y0,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LineSegmentSp {
    pub x1_sp: f64,
    pub y1_sp: f64,
    pub x2_sp: f64,
    pub y2_sp: f64,
    pub stroke_width_sp: f64,
}

impl LineSegmentSp {
    pub fn new(x1_sp: f64, y1_sp: f64, x2_sp: f64, y2_sp: f64, stroke_width_sp: f64) -> Self {
        Self {
            x1_sp,
            y1_sp,
            x2_sp,
            y2_sp,
            stroke_width_sp,
        }
    }
    pub fn translate(&self, dx: f64, dy: f64) -> Self {
        Self::new(
            self.x1_sp + dx,
            self.y1_sp + dy,
            self.x2_sp + dx,
            self.y2_sp + dy,
            self.stroke_width_sp,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalSign {
    DoubleFlat,
    Flat,
    Natural,
    Sharp,
    DoubleSharp,
}

impl AccidentalSign {
    pub fn meta(self) -> (&'static str, f64) {
        match self {
            Self::DoubleFlat => ("bb", 1.05),
            Self::Flat => ("b", 0.62),
            Self::Natural => ("♮", 0.56),
            Self::Sharp => ("#", 0.68),
            Self::DoubleSharp => ("x", 0.78),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccidentalPlacement {
    Leading,
    Trailing,
    Standalone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlashStyle {
    None,
    SlashThrough,
    SlashTrailing,
    PlusTrailing,
    BackslashThrough,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FigureStackOrder {
    AutoReorderDescending,
    StrictDescending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParenthesisStyle {
    Round,
    Square,
}

impl ParenthesisStyle {
    pub fn pair(self) -> (&'static str, &'static str, f64) {
        match self {
            Self::Round => ("(", ")", 0.32),
            Self::Square => ("[", "]", 0.36),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiguredBassRowItem {
    pub interval: Option<u8>,
    pub accidental: Option<AccidentalSign>,
    pub accidental_placement: AccidentalPlacement,
    pub slash_style: SlashStyle,
    pub parenthesized: bool,
    pub parenthesis_style: ParenthesisStyle,
    pub resolution_target: Option<u8>,
}

impl FiguredBassRowItem {
    pub fn figure(interval: u8) -> Self {
        Self {
            interval: Some(interval),
            accidental: None,
            accidental_placement: AccidentalPlacement::Leading,
            slash_style: SlashStyle::None,
            parenthesized: false,
            parenthesis_style: ParenthesisStyle::Round,
            resolution_target: None,
        }
    }
    pub fn standalone_accidental(accidental: AccidentalSign) -> Self {
        Self {
            interval: None,
            accidental: Some(accidental),
            accidental_placement: AccidentalPlacement::Standalone,
            slash_style: SlashStyle::None,
            parenthesized: false,
            parenthesis_style: ParenthesisStyle::Round,
            resolution_target: None,
        }
    }
    pub fn with_accidental(mut self, acc: AccidentalSign, placement: AccidentalPlacement) -> Self {
        self.accidental = Some(acc);
        self.accidental_placement = placement;
        self
    }
    pub fn with_slash(mut self, slash: SlashStyle) -> Self {
        self.slash_style = slash;
        self
    }
    pub fn with_parentheses(mut self, style: ParenthesisStyle) -> Self {
        self.parenthesized = true;
        self.parenthesis_style = style;
        self
    }
    pub fn with_resolution(mut self, target: u8) -> Self {
        self.resolution_target = Some(target);
        self
    }
    pub fn effective_interval_rank(&self) -> u8 {
        match self.interval {
            Some(v) => v,
            None => 3,
        }
    }
    pub fn format_text(&self) -> String {
        let mut s = String::new();
        if let (Some(a), AccidentalPlacement::Leading) =
            (self.accidental, self.accidental_placement)
        {
            s.push_str(a.meta().0);
        }
        match self.interval {
            Some(n) => s.push_str(&n.to_string()),
            None => {
                if let Some(a) = self.accidental {
                    s.push_str(a.meta().0);
                }
            }
        }
        match self.slash_style {
            SlashStyle::None => {}
            SlashStyle::SlashThrough | SlashStyle::SlashTrailing => s.push('/'),
            SlashStyle::PlusTrailing => s.push('+'),
            SlashStyle::BackslashThrough => s.push('\\'),
        }
        if let (Some(a), AccidentalPlacement::Trailing) =
            (self.accidental, self.accidental_placement)
        {
            if self.interval.is_some() {
                s.push_str(a.meta().0);
            }
        }
        if let Some(t) = self.resolution_target {
            s.push('-');
            s.push_str(&t.to_string());
        }
        if self.parenthesized {
            let (l, r, _) = self.parenthesis_style.pair();
            format!("{}{}{}", l, s, r)
        } else {
            s
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FiguredBassShorthand {
    RootTriad53,
    FirstInversionTriad6,
    SecondInversionTriad64,
    RootSeventh7,
    FirstInversionSeventh65,
    SecondInversionSeventh43,
    ThirdInversionSeventh42,
    Suspension43,
    Suspension98,
    Custom,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiguredBassSpec {
    pub items: Vec<FiguredBassRowItem>,
    pub extender_end_tick: Option<u64>,
    pub tasto_solo: bool,
}

impl FiguredBassSpec {
    pub fn from_shorthand(s: FiguredBassShorthand) -> Self {
        let items = match s {
            FiguredBassShorthand::RootTriad53 => {
                vec![FiguredBassRowItem::figure(5), FiguredBassRowItem::figure(3)]
            }
            FiguredBassShorthand::FirstInversionTriad6 => vec![FiguredBassRowItem::figure(6)],
            FiguredBassShorthand::SecondInversionTriad64 => {
                vec![FiguredBassRowItem::figure(6), FiguredBassRowItem::figure(4)]
            }
            FiguredBassShorthand::RootSeventh7 => vec![FiguredBassRowItem::figure(7)],
            FiguredBassShorthand::FirstInversionSeventh65 => {
                vec![FiguredBassRowItem::figure(6), FiguredBassRowItem::figure(5)]
            }
            FiguredBassShorthand::SecondInversionSeventh43 => {
                vec![FiguredBassRowItem::figure(4), FiguredBassRowItem::figure(3)]
            }
            FiguredBassShorthand::ThirdInversionSeventh42 => {
                vec![FiguredBassRowItem::figure(4), FiguredBassRowItem::figure(2)]
            }
            FiguredBassShorthand::Suspension43 => {
                vec![FiguredBassRowItem::figure(4).with_resolution(3)]
            }
            FiguredBassShorthand::Suspension98 => {
                vec![FiguredBassRowItem::figure(9).with_resolution(8)]
            }
            FiguredBassShorthand::Custom => Vec::new(),
        };
        Self {
            items,
            extender_end_tick: None,
            tasto_solo: false,
        }
    }
    pub fn with_extender_end_tick(mut self, t: u64) -> Self {
        self.extender_end_tick = Some(t);
        self
    }
    pub fn canonical_stack(&self) -> Vec<FiguredBassRowItem> {
        let mut sorted = self.items.clone();
        sorted.sort_by(|a, b| {
            b.effective_interval_rank()
                .cmp(&a.effective_interval_rank())
                .then_with(|| a.format_text().cmp(&b.format_text()))
        });
        sorted
    }
    pub fn detect_shorthand(&self) -> FiguredBassShorthand {
        if let [only] = self.items.as_slice() {
            if only.interval == Some(4) && only.resolution_target == Some(3) {
                return FiguredBassShorthand::Suspension43;
            }
            if only.interval == Some(9) && only.resolution_target == Some(8) {
                return FiguredBassShorthand::Suspension98;
            }
        }
        let ranks: Vec<u8> = self
            .canonical_stack()
            .iter()
            .filter_map(|i| i.interval)
            .collect();
        match ranks.as_slice() {
            [5, 3] => FiguredBassShorthand::RootTriad53,
            [6] => FiguredBassShorthand::FirstInversionTriad6,
            [6, 4] => FiguredBassShorthand::SecondInversionTriad64,
            [7] => FiguredBassShorthand::RootSeventh7,
            [6, 5] => FiguredBassShorthand::FirstInversionSeventh65,
            [4, 3] => FiguredBassShorthand::SecondInversionSeventh43,
            [4, 2] => FiguredBassShorthand::ThirdInversionSeventh42,
            _ => FiguredBassShorthand::Custom,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RomanDegree {
    I,
    II,
    III,
    IV,
    V,
    VI,
    VII,
}

impl RomanDegree {
    pub fn text(self, upper: bool) -> &'static str {
        const UP: [&str; 7] = ["I", "II", "III", "IV", "V", "VI", "VII"];
        const LO: [&str; 7] = ["i", "ii", "iii", "iv", "v", "vi", "vii"];
        let i = match self {
            Self::I => 0,
            Self::II => 1,
            Self::III => 2,
            Self::IV => 3,
            Self::V => 4,
            Self::VI => 5,
            Self::VII => 6,
        };
        if upper { UP[i] } else { LO[i] }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChordQuality {
    Major,
    Minor,
    Diminished,
    HalfDiminished,
    Augmented,
    Dominant,
    Neapolitan,
    ItalianSixth,
    FrenchSixth,
    GermanSixth,
}

impl ChordQuality {
    pub fn format_degree(self, degree: RomanDegree) -> String {
        let base = match self {
            Self::Neapolitan => "N",
            Self::ItalianSixth => "It+6",
            Self::FrenchSixth => "Fr+6",
            Self::GermanSixth => "Ger+6",
            _ => degree.text(matches!(
                self,
                Self::Major | Self::Augmented | Self::Dominant
            )),
        };
        let sfx = match self {
            Self::Diminished => "°",
            Self::HalfDiminished => "ø",
            Self::Augmented => "+",
            _ => "",
        };
        format!("{}{}", base, sfx)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InversionFigure {
    None,
    TriadFirst6,
    TriadSecond64,
    SeventhRoot7,
    SeventhFirst65,
    SeventhSecond43,
    SeventhThird42,
    NinthRoot9,
    Custom(Vec<u8>),
}

impl InversionFigure {
    pub fn stacked_digits(&self) -> Vec<u8> {
        match self {
            Self::None => Vec::new(),
            Self::TriadFirst6 => vec![6],
            Self::TriadSecond64 => vec![6, 4],
            Self::SeventhRoot7 => vec![7],
            Self::SeventhFirst65 => vec![6, 5],
            Self::SeventhSecond43 => vec![4, 3],
            Self::SeventhThird42 => vec![4, 2],
            Self::NinthRoot9 => vec![9],
            Self::Custom(v) => v.clone(),
        }
    }
    pub fn inline_text(&self) -> String {
        self.stacked_digits()
            .iter()
            .map(|d| d.to_string())
            .collect::<Vec<String>>()
            .join("/")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppliedChordLayoutMode {
    StackedVertical,
    InlineSlash,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppliedTargetSpec {
    pub leading_accidental: Option<AccidentalSign>,
    pub degree: RomanDegree,
    pub quality: ChordQuality,
    pub secondary_target: Option<Box<AppliedTargetSpec>>,
}

impl AppliedTargetSpec {
    pub fn simple(degree: RomanDegree, quality: ChordQuality) -> Self {
        Self {
            leading_accidental: None,
            degree,
            quality,
            secondary_target: None,
        }
    }
    pub fn with_secondary_target(mut self, target: AppliedTargetSpec) -> Self {
        self.secondary_target = Some(Box::new(target));
        self
    }
    pub fn nesting_depth(&self) -> usize {
        match &self.secondary_target {
            Some(i) => 1 + i.nesting_depth(),
            None => 1,
        }
    }
    pub fn format_text(&self) -> String {
        let mut out = String::new();
        if let Some(a) = self.leading_accidental {
            out.push_str(a.meta().0);
        }
        out.push_str(&self.quality.format_degree(self.degree));
        if let Some(i) = &self.secondary_target {
            out.push('/');
            out.push_str(&i.format_text());
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NonChordToneKind {
    PassingTone,
    NeighborTone,
    Suspension,
    Appoggiatura,
    EscapeTone,
    Anticipation,
    PedalPoint,
    Retardation,
}

impl NonChordToneKind {
    pub fn short_tag(self) -> &'static str {
        match self {
            Self::PassingTone => "PT",
            Self::NeighborTone => "NT",
            Self::Suspension => "SUS",
            Self::Appoggiatura => "APP",
            Self::EscapeTone => "ESC",
            Self::Anticipation => "ANT",
            Self::PedalPoint => "PED",
            Self::Retardation => "RET",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NonChordToneAnnotation {
    pub kind: NonChordToneKind,
    pub interval_label: Option<String>,
    pub parenthesized: bool,
    pub parenthesis_style: ParenthesisStyle,
}

impl NonChordToneAnnotation {
    pub fn new(kind: NonChordToneKind) -> Self {
        Self {
            kind,
            interval_label: None,
            parenthesized: true,
            parenthesis_style: ParenthesisStyle::Round,
        }
    }
    pub fn with_interval_label(mut self, label: impl Into<String>) -> Self {
        self.interval_label = Some(label.into());
        self
    }
    pub fn format_text(&self) -> String {
        let mut s = String::from(self.kind.short_tag());
        if let Some(l) = &self.interval_label {
            if !l.is_empty() {
                s.push(' ');
                s.push_str(l);
            }
        }
        if self.parenthesized {
            let (l, r, _) = self.parenthesis_style.pair();
            format!("{}{}{}", l, s, r)
        } else {
            s
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CadenceKind {
    PerfectAuthentic,
    ImperfectAuthentic,
    Half,
    Deceptive,
    Plagal,
}

impl CadenceKind {
    pub fn short_tag(self) -> &'static str {
        match self {
            Self::PerfectAuthentic => "PAC",
            Self::ImperfectAuthentic => "IAC",
            Self::Half => "HC",
            Self::Deceptive => "DC",
            Self::Plagal => "PC",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyContextLabel {
    pub tonic_name: String,
    pub mode: KeyMode,
}

impl KeyContextLabel {
    pub fn new(tonic_name: impl Into<String>, mode: KeyMode) -> Self {
        Self {
            tonic_name: tonic_name.into(),
            mode,
        }
    }
    pub fn display_label(&self) -> String {
        format!("{}:", self.tonic_name.trim())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomanNumeralSpec {
    pub key_label: Option<KeyContextLabel>,
    pub leading_accidental: Option<AccidentalSign>,
    pub degree: RomanDegree,
    pub quality: ChordQuality,
    pub inversion: InversionFigure,
    pub applied_target: Option<AppliedTargetSpec>,
    pub non_chord_tones: Vec<NonChordToneAnnotation>,
    pub parenthesized: bool,
    pub parenthesis_style: ParenthesisStyle,
    pub cadence: Option<CadenceKind>,
    pub pivot_secondary: Option<Box<RomanNumeralSpec>>,
    pub extender_end_tick: Option<u64>,
}

impl RomanNumeralSpec {
    pub fn new(degree: RomanDegree, quality: ChordQuality, inversion: InversionFigure) -> Self {
        Self {
            key_label: None,
            leading_accidental: None,
            degree,
            quality,
            inversion,
            applied_target: None,
            non_chord_tones: Vec::new(),
            parenthesized: false,
            parenthesis_style: ParenthesisStyle::Round,
            cadence: None,
            pivot_secondary: None,
            extender_end_tick: None,
        }
    }
    pub fn with_key_label(mut self, k: KeyContextLabel) -> Self {
        self.key_label = Some(k);
        self
    }
    pub fn with_applied_target(mut self, t: AppliedTargetSpec) -> Self {
        self.applied_target = Some(t);
        self
    }
    pub fn with_non_chord_tone(mut self, n: NonChordToneAnnotation) -> Self {
        self.non_chord_tones.push(n);
        self
    }
    pub fn with_parentheses(mut self, s: ParenthesisStyle) -> Self {
        self.parenthesized = true;
        self.parenthesis_style = s;
        self
    }
    pub fn with_cadence(mut self, c: CadenceKind) -> Self {
        self.cadence = Some(c);
        self
    }
    pub fn with_pivot_secondary(mut self, s: RomanNumeralSpec) -> Self {
        self.pivot_secondary = Some(Box::new(s));
        self
    }
    pub fn format_numerator_core(&self) -> String {
        let mut s = String::new();
        if let Some(a) = self.leading_accidental {
            s.push_str(a.meta().0);
        }
        s.push_str(&self.quality.format_degree(self.degree));
        s
    }
    pub fn format_full_inline(&self) -> String {
        let mut out = String::new();
        if let Some(kl) = &self.key_label {
            out.push_str(&kl.display_label());
            out.push(' ');
        }
        let mut body = self.format_numerator_core();
        body.push_str(&self.inversion.inline_text());
        if let Some(t) = &self.applied_target {
            body.push('/');
            body.push_str(&t.format_text());
        }
        if self.parenthesized {
            let (l, r, _) = self.parenthesis_style.pair();
            out.push_str(l);
            out.push_str(&body);
            out.push_str(r);
        } else {
            out.push_str(&body);
        }
        out
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BassAnchorAlignment {
    NoteheadCenter,
    StemAxis,
    OpticalRomanCoreCenter,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HarmonyRowKind {
    FiguredBass,
    PrimaryRoman,
    SecondaryPivotRoman,
    NonChordToneAndCadence,
}

impl HarmonyRowKind {
    pub fn meta(self) -> (&'static str, &'static str) {
        match self {
            Self::FiguredBass => ("数字低音行", "FB"),
            Self::PrimaryRoman => ("主调和声功能行", "RN1"),
            Self::SecondaryPivotRoman => ("副调转调枢纽行", "RN2"),
            Self::NonChordToneAndCadence => ("和弦外音与终止式行", "NCT"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BassNoteAnchor {
    pub anchor_id: u64,
    pub measure_number: u32,
    pub tick: u64,
    pub notehead_center_x_sp: f64,
    pub stem_axis_x_sp: f64,
    pub notehead_width_sp: f64,
    pub lowest_staff_or_note_y_sp: f64,
    pub lyric_bottom_y_sp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HarmonyEvent {
    pub event_id: u64,
    pub anchor_id: u64,
    pub figured_bass: Option<FiguredBassSpec>,
    pub roman_numeral: Option<RomanNumeralSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HarmonyLayoutConfig {
    pub figure_stack_order: FigureStackOrder,
    pub applied_layout_mode: AppliedChordLayoutMode,
    pub bass_alignment: BassAnchorAlignment,
    pub row_order: Vec<HarmonyRowKind>,
    pub staff_clearance_sp: f64,
    pub lyric_clearance_sp: f64,
    pub inter_row_gap_sp: f64,
    pub min_horizontal_gap_sp: f64,
    pub figure_font_height_sp: f64,
    pub figure_stack_leading_sp: f64,
    pub roman_font_height_sp: f64,
    pub nct_font_height_sp: f64,
    pub max_applied_depth: usize,
    pub max_horizontal_shift_before_column_hint_sp: f64,
    pub slash_conflicts_with_explicit_accidental: bool,
}

impl Default for HarmonyLayoutConfig {
    fn default() -> Self {
        Self {
            figure_stack_order: FigureStackOrder::AutoReorderDescending,
            applied_layout_mode: AppliedChordLayoutMode::StackedVertical,
            bass_alignment: BassAnchorAlignment::OpticalRomanCoreCenter,
            row_order: vec![
                HarmonyRowKind::FiguredBass,
                HarmonyRowKind::PrimaryRoman,
                HarmonyRowKind::SecondaryPivotRoman,
                HarmonyRowKind::NonChordToneAndCadence,
            ],
            staff_clearance_sp: 1.5,
            lyric_clearance_sp: 0.75,
            inter_row_gap_sp: 0.65,
            min_horizontal_gap_sp: 0.45,
            figure_font_height_sp: 1.15,
            figure_stack_leading_sp: 0.22,
            roman_font_height_sp: 1.35,
            nct_font_height_sp: 0.95,
            max_applied_depth: 2,
            max_horizontal_shift_before_column_hint_sp: 0.90,
            slash_conflicts_with_explicit_accidental: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HarmonySystemInput {
    pub system_id: String,
    pub anchors: Vec<BassNoteAnchor>,
    pub events: Vec<HarmonyEvent>,
    pub system_right_margin_x_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionedFigureGlyph {
    pub stack_index: usize,
    pub interval: Option<u8>,
    pub formatted_text: String,
    pub bounds_sp: RectSp,
    pub accidental_bounds_sp: Option<RectSp>,
    pub slash_segment_sp: Option<LineSegmentSp>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionedRomanParts {
    pub key_prefix_bounds_sp: Option<RectSp>,
    pub numerator_core_bounds_sp: RectSp,
    pub inversion_bounds_sp: Option<RectSp>,
    pub fraction_bar_sp: Option<LineSegmentSp>,
    pub denominator_bounds_sp: Option<RectSp>,
    pub formatted_inline: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionedExtenderLine {
    pub start_tick: u64,
    pub end_tick: u64,
    pub segment_sp: LineSegmentSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PositionedHarmonyItem {
    pub event_id: u64,
    pub anchor_id: u64,
    pub row_kind: HarmonyRowKind,
    pub target_anchor_x_sp: f64,
    pub optical_center_x_sp: f64,
    pub applied_horizontal_shift_sp: f64,
    pub bounds_sp: RectSp,
    pub figure_glyphs: Vec<PositionedFigureGlyph>,
    pub roman_parts: Option<PositionedRomanParts>,
    pub nct_labels: Vec<String>,
    pub cadence_label: Option<String>,
    pub extender_line: Option<PositionedExtenderLine>,
    pub detected_shorthand: Option<FiguredBassShorthand>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RowBaselineLayout {
    pub row_kind: HarmonyRowKind,
    pub top_y_sp: f64,
    pub baseline_y_sp: f64,
    pub bottom_y_sp: f64,
    pub item_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnExpansionHint {
    pub anchor_id: u64,
    pub row_kind: HarmonyRowKind,
    pub required_extra_width_sp: f64,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HarmonyDiagnostic {
    pub severity: DiagnosticSeverity,
    pub event_id: Option<u64>,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HarmonySpecError {
    InvalidConfig(String),
    InvalidGeometry(String),
    DuplicateId(&'static str, u64),
    UnknownAnchorId(u64, u64),
    EmptyHarmonyEvent(u64),
    NonMonotonicAnchorSequence(u64, u64),
    InvalidFigureInterval(u64, u8),
    DuplicateFigureInterval(u64, u8),
    UnsortedFigureStack(u64, u8, u8),
    ConflictingAccidentalAndSlash(u64, Option<u8>),
    InvalidResolutionTarget(u64, Option<u8>, u8),
    InvalidAppliedDenominator(u64, String),
    AppliedDepthExceeded(u64, usize, usize),
    InvalidExtenderRange(u64, u64, u64),
    InvalidKeyContext(u64, String),
}

impl fmt::Display for HarmonySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(d) => write!(f, "和声排版配置无效：{}", d),
            Self::InvalidGeometry(d) => write!(f, "谱表几何参数无效：{}", d),
            Self::DuplicateId(k, id) => write!(f, "存在重复的{}编号：{}", k, id),
            Self::UnknownAnchorId(e, a) => write!(f, "和声事件 {} 引用了不存在的低音锚点 {}", e, a),
            Self::EmptyHarmonyEvent(e) => {
                write!(f, "和声事件 {} 未包含任何数字低音或罗马数字内容", e)
            }
            Self::NonMonotonicAnchorSequence(p, n) => {
                write!(f, "低音锚点序列未单调递增：{} -> {}", p, n)
            }
            Self::InvalidFigureInterval(e, i) => write!(
                f,
                "和声事件 {} 的数字低音音程 {} 超出有效范围（1..=15）",
                e, i
            ),
            Self::DuplicateFigureInterval(e, i) => {
                write!(f, "和声事件 {} 的数字低音堆叠存在重复音程 {}", e, i)
            }
            Self::UnsortedFigureStack(e, u, l) => write!(
                f,
                "和声事件 {} 的数字低音未按严格降序排列：{} < {}",
                e, u, l
            ),
            Self::ConflictingAccidentalAndSlash(e, i) => write!(
                f,
                "和声事件 {} 的音程 {:?} 同时包含显式变音符与斜杠增度记号",
                e, i
            ),
            Self::InvalidResolutionTarget(e, s, t) => {
                write!(f, "和声事件 {} 的数字低音解决目标 {:?}->{} 非法", e, s, t)
            }
            Self::InvalidAppliedDenominator(e, r) => {
                write!(f, "和声事件 {} 的离调副属分母无效：{}", e, r)
            }
            Self::AppliedDepthExceeded(e, d, m) => write!(
                f,
                "和声事件 {} 的离调副属嵌套层级 {} 超过配置上限 {}",
                e, d, m
            ),
            Self::InvalidExtenderRange(e, s, t) => write!(
                f,
                "和声事件 {} 的持续延续线终点拍 {} 必须晚于起点拍 {}",
                e, t, s
            ),
            Self::InvalidKeyContext(e, d) => write!(f, "和声事件 {} 的调性标签无效：{}", e, d),
        }
    }
}

impl Error for HarmonySpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct HarmonyCollisionAudit {
    pub intra_row_overlaps: usize,
    pub inter_row_overlaps: usize,
    pub staff_or_lyric_violations: usize,
    pub min_observed_horizontal_gap_sp: Option<f64>,
    pub min_observed_vertical_gap_sp: Option<f64>,
}

impl HarmonyCollisionAudit {
    pub fn is_collision_free(&self) -> bool {
        self.intra_row_overlaps == 0
            && self.inter_row_overlaps == 0
            && self.staff_or_lyric_violations == 0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HarmonyLayoutResult {
    pub system_id: String,
    pub row_baselines: Vec<RowBaselineLayout>,
    pub items: Vec<PositionedHarmonyItem>,
    pub column_expansion_hints: Vec<ColumnExpansionHint>,
    pub diagnostics: Vec<HarmonyDiagnostic>,
    pub audit: HarmonyCollisionAudit,
    pub system_bounds_sp: Option<RectSp>,
    pub layout_fingerprint: u64,
}

impl HarmonyLayoutResult {
    pub fn items_in_row(&self, row: HarmonyRowKind) -> Vec<&PositionedHarmonyItem> {
        self.items.iter().filter(|it| it.row_kind == row).collect()
    }
    pub fn find_item(&self, event_id: u64, row: HarmonyRowKind) -> Option<&PositionedHarmonyItem> {
        self.items
            .iter()
            .find(|it| it.event_id == event_id && it.row_kind == row)
    }
    pub fn render_deterministic_snapshot(&self) -> String {
        let mut lines = vec![format!(
            "SYSTEM={} FP={:016x} CLEAN={} OVERLAPS={}/{}/{}",
            self.system_id,
            self.layout_fingerprint,
            self.audit.is_collision_free(),
            self.audit.intra_row_overlaps,
            self.audit.inter_row_overlaps,
            self.audit.staff_or_lyric_violations
        )];
        for r in &self.row_baselines {
            lines.push(format!(
                "ROW={} TOP={:.3} BASE={:.3} BOT={:.3} N={}",
                r.row_kind.meta().1,
                r.top_y_sp,
                r.baseline_y_sp,
                r.bottom_y_sp,
                r.item_count
            ));
        }
        for it in &self.items {
            let lbl = item_label(it);
            lines.push(format!(
                "ITEM E={} A={} R={} X={:.3} Y={:.3} W={:.3} H={:.3} DX={:.3} T={}",
                it.event_id,
                it.anchor_id,
                it.row_kind.meta().1,
                it.bounds_sp.x_sp,
                it.bounds_sp.y_sp,
                it.bounds_sp.width_sp,
                it.bounds_sp.height_sp,
                it.applied_horizontal_shift_sp,
                lbl
            ));
        }
        lines.join("\n")
    }
}

fn item_label(it: &PositionedHarmonyItem) -> String {
    if let Some(rp) = &it.roman_parts {
        return rp.formatted_inline.clone();
    }
    if !it.figure_glyphs.is_empty() {
        return it
            .figure_glyphs
            .iter()
            .map(|g| g.formatted_text.as_str())
            .collect::<Vec<&str>>()
            .join("|");
    }
    let mut parts = it.nct_labels.clone();
    if let Some(cad) = &it.cadence_label {
        parts.push(cad.clone());
    }
    if parts.is_empty() {
        String::from("-")
    } else {
        parts.join(" ")
    }
}

type DraftEntry = (PositionedHarmonyItem, u64, f64, Option<u64>);

#[derive(Debug, Clone)]
pub struct HarmonyEngravingEngine {
    config: HarmonyLayoutConfig,
}

impl HarmonyEngravingEngine {
    pub fn new(config: HarmonyLayoutConfig) -> Result<Self, HarmonySpecError> {
        validate_config(&config)?;
        Ok(Self { config })
    }
    pub fn with_default_config() -> Self {
        Self {
            config: HarmonyLayoutConfig::default(),
        }
    }
    pub fn config(&self) -> &HarmonyLayoutConfig {
        &self.config
    }

    pub fn validate_input(&self, input: &HarmonySystemInput) -> Result<(), HarmonySpecError> {
        if input.system_id.trim().is_empty() {
            return Err(HarmonySpecError::InvalidGeometry(String::from(
                "谱表系统标识不能为空",
            )));
        }
        if !input.system_right_margin_x_sp.is_finite() || input.system_right_margin_x_sp <= 0.0 {
            return Err(HarmonySpecError::InvalidGeometry(String::from(
                "谱表右边界必须为正有限数",
            )));
        }
        let mut amap: BTreeMap<u64, &BassNoteAnchor> = BTreeMap::new();
        let mut prev: Option<&BassNoteAnchor> = None;
        for a in &input.anchors {
            let nums = [
                a.notehead_center_x_sp,
                a.stem_axis_x_sp,
                a.notehead_width_sp,
                a.lowest_staff_or_note_y_sp,
            ];
            if nums.iter().any(|v| !v.is_finite())
                || a.notehead_width_sp <= 0.0
                || matches!(a.lyric_bottom_y_sp, Some(y) if !y.is_finite())
            {
                return Err(HarmonySpecError::InvalidGeometry(format!(
                    "低音锚点 {} 包含非法或非有限几何参数",
                    a.anchor_id
                )));
            }
            if amap.insert(a.anchor_id, a).is_some() {
                return Err(HarmonySpecError::DuplicateId("低音锚点", a.anchor_id));
            }
            if let Some(p) = prev {
                if a.tick < p.tick || a.notehead_center_x_sp < p.notehead_center_x_sp {
                    return Err(HarmonySpecError::NonMonotonicAnchorSequence(
                        p.anchor_id,
                        a.anchor_id,
                    ));
                }
            }
            prev = Some(a);
        }
        let mut seen = BTreeSet::new();
        for ev in &input.events {
            if !seen.insert(ev.event_id) {
                return Err(HarmonySpecError::DuplicateId("和声事件", ev.event_id));
            }
            let Some(&a) = amap.get(&ev.anchor_id) else {
                return Err(HarmonySpecError::UnknownAnchorId(ev.event_id, ev.anchor_id));
            };
            if ev.figured_bass.is_none() && ev.roman_numeral.is_none() {
                return Err(HarmonySpecError::EmptyHarmonyEvent(ev.event_id));
            }
            if let Some(fb) = &ev.figured_bass {
                validate_fb(ev.event_id, a.tick, fb, &self.config)?;
            }
            if let Some(rn) = &ev.roman_numeral {
                validate_rn(ev.event_id, a.tick, rn, &self.config)?;
            }
        }
        Ok(())
    }

    pub fn layout(
        &self,
        input: &HarmonySystemInput,
    ) -> Result<HarmonyLayoutResult, HarmonySpecError> {
        self.validate_input(input)?;
        let amap: BTreeMap<u64, &BassNoteAnchor> =
            input.anchors.iter().map(|a| (a.anchor_id, a)).collect();
        let t2x: BTreeMap<u64, f64> = input
            .anchors
            .iter()
            .map(|a| (a.tick, a.notehead_center_x_sp))
            .collect();

        let mut sorted: Vec<&HarmonyEvent> = input.events.iter().collect();
        sorted.sort_by(|a, b| {
            let ta = match amap.get(&a.anchor_id) {
                Some(x) => x.tick,
                None => 0,
            };
            let tb = match amap.get(&b.anchor_id) {
                Some(x) => x.tick,
                None => 0,
            };
            ta.cmp(&tb).then_with(|| a.event_id.cmp(&b.event_id))
        });

        let mut diags = Vec::new();
        let mut rows: BTreeMap<HarmonyRowKind, Vec<DraftEntry>> = BTreeMap::new();
        for ev in sorted {
            let Some(&a) = amap.get(&ev.anchor_id) else {
                return Err(HarmonySpecError::UnknownAnchorId(ev.event_id, ev.anchor_id));
            };
            let tx = match self.config.bass_alignment {
                BassAnchorAlignment::StemAxis => a.stem_axis_x_sp,
                _ => a.notehead_center_x_sp,
            };
            if let Some(fb) = &ev.figured_bass {
                let d = build_fb(ev.event_id, a, tx, fb, &self.config, &mut diags);
                rows.entry(HarmonyRowKind::FiguredBass).or_default().push(d);
            }
            if let Some(rn) = &ev.roman_numeral {
                let p = build_rn(
                    ev.event_id,
                    a,
                    HarmonyRowKind::PrimaryRoman,
                    tx,
                    rn,
                    &self.config,
                );
                rows.entry(HarmonyRowKind::PrimaryRoman)
                    .or_default()
                    .push(p);
                if let Some(sec) = &rn.pivot_secondary {
                    let s = build_rn(
                        ev.event_id,
                        a,
                        HarmonyRowKind::SecondaryPivotRoman,
                        tx,
                        sec,
                        &self.config,
                    );
                    rows.entry(HarmonyRowKind::SecondaryPivotRoman)
                        .or_default()
                        .push(s);
                }
                if !rn.non_chord_tones.is_empty() || rn.cadence.is_some() {
                    let n = build_nct(ev.event_id, a, tx, rn, &self.config);
                    rows.entry(HarmonyRowKind::NonChordToneAndCadence)
                        .or_default()
                        .push(n);
                }
            }
        }

        let mut cy = input
            .anchors
            .iter()
            .map(|a| anchor_floor(a, &self.config))
            .fold(0.0_f64, f64::max);
        let (mut baselines, mut items, mut hints) = (Vec::new(), Vec::new(), Vec::new());

        for &rk in &self.config.row_order {
            let Some(drafts) = rows.remove(&rk) else {
                continue;
            };
            if drafts.is_empty() {
                continue;
            }
            let max_h = drafts
                .iter()
                .map(|d| d.0.bounds_sp.height_sp)
                .fold(0.0_f64, f64::max);
            let max_b = drafts.iter().map(|d| d.2).fold(0.0_f64, f64::max);
            let (top_y, base_y, bot_y) = (cy, cy + max_b, cy + max_h);
            baselines.push(RowBaselineLayout {
                row_kind: rk,
                top_y_sp: top_y,
                baseline_y_sp: base_y,
                bottom_y_sp: bot_y,
                item_count: drafts.len(),
            });

            let mut prev_r: Option<f64> = None;
            for (mut it, tick, _, ext_end) in drafts {
                let want_x = match self.config.bass_alignment {
                    BassAnchorAlignment::OpticalRomanCoreCenter => {
                        it.target_anchor_x_sp - it.optical_center_x_sp
                    }
                    _ => it.target_anchor_x_sp - it.bounds_sp.width_sp * 0.5,
                };
                let px = match prev_r {
                    Some(pr) => want_x.max(pr + self.config.min_horizontal_gap_sp),
                    None => want_x,
                };
                let dx = px - want_x;
                if dx > self.config.max_horizontal_shift_before_column_hint_sp {
                    let extra = dx - self.config.max_horizontal_shift_before_column_hint_sp;
                    let rname = rk.meta().0;
                    hints.push(ColumnExpansionHint {
                        anchor_id: it.anchor_id,
                        row_kind: rk,
                        required_extra_width_sp: extra,
                        reason: format!(
                            "{}在锚点 {} 处右移 {:.2} sp，建议扩展列宽 {:.2} sp",
                            rname, it.anchor_id, dx, extra
                        ),
                    });
                    diags.push(HarmonyDiagnostic {
                        severity: DiagnosticSeverity::Warning,
                        event_id: Some(it.event_id),
                        code: String::from("W77_COLUMN_CROWDING"),
                        message: format!(
                            "事件 {} 在{}出现水平拥挤，已自动右移 {:.2} sp",
                            it.event_id, rname, dx
                        ),
                    });
                }
                translate_item(&mut it, px, top_y, dx, self.config.bass_alignment);
                if let Some(et) = ext_end {
                    it.extender_line = Some(build_extender(
                        tick,
                        et,
                        &it.bounds_sp,
                        base_y,
                        &t2x,
                        input.system_right_margin_x_sp,
                    ));
                }
                prev_r = Some(it.bounds_sp.right_sp());
                items.push(it);
            }
            cy = bot_y + self.config.inter_row_gap_sp;
        }

        let audit = compute_audit(&items, &baselines, &input.anchors, &self.config);
        let sys_bounds = items.iter().fold(None::<RectSp>, |acc, it| {
            Some(match acc {
                Some(b) => b.union_with(&it.bounds_sp),
                None => it.bounds_sp,
            })
        });
        let fp = compute_fingerprint(&input.system_id, &baselines, &items);
        Ok(HarmonyLayoutResult {
            system_id: input.system_id.clone(),
            row_baselines: baselines,
            items,
            column_expansion_hints: hints,
            diagnostics: diags,
            audit,
            system_bounds_sp: sys_bounds,
            layout_fingerprint: fp,
        })
    }
}

fn anchor_floor(a: &BassNoteAnchor, cfg: &HarmonyLayoutConfig) -> f64 {
    let sf = a.lowest_staff_or_note_y_sp + cfg.staff_clearance_sp;
    match a.lyric_bottom_y_sp {
        Some(ly) => sf.max(ly + cfg.lyric_clearance_sp),
        None => sf,
    }
}

fn empty_item(
    eid: u64,
    aid: u64,
    rk: HarmonyRowKind,
    tx: f64,
    ox: f64,
    w: f64,
    h: f64,
) -> PositionedHarmonyItem {
    PositionedHarmonyItem {
        event_id: eid,
        anchor_id: aid,
        row_kind: rk,
        target_anchor_x_sp: tx,
        optical_center_x_sp: ox,
        applied_horizontal_shift_sp: 0.0,
        bounds_sp: RectSp::new(0.0, 0.0, w, h),
        figure_glyphs: Vec::new(),
        roman_parts: None,
        nct_labels: Vec::new(),
        cadence_label: None,
        extender_line: None,
        detected_shorthand: None,
    }
}

fn translate_item(
    it: &mut PositionedHarmonyItem,
    dx: f64,
    dy: f64,
    shift: f64,
    align: BassAnchorAlignment,
) {
    it.bounds_sp = it.bounds_sp.translate(dx, dy);
    it.applied_horizontal_shift_sp = shift;
    it.optical_center_x_sp = match align {
        BassAnchorAlignment::OpticalRomanCoreCenter => dx + it.optical_center_x_sp,
        _ => it.bounds_sp.center_x_sp(),
    };
    for g in &mut it.figure_glyphs {
        g.bounds_sp = g.bounds_sp.translate(dx, dy);
        g.accidental_bounds_sp = g.accidental_bounds_sp.map(|r| r.translate(dx, dy));
        g.slash_segment_sp = g.slash_segment_sp.map(|s| s.translate(dx, dy));
    }
    if let Some(rp) = &mut it.roman_parts {
        rp.key_prefix_bounds_sp = rp.key_prefix_bounds_sp.map(|r| r.translate(dx, dy));
        rp.numerator_core_bounds_sp = rp.numerator_core_bounds_sp.translate(dx, dy);
        rp.inversion_bounds_sp = rp.inversion_bounds_sp.map(|r| r.translate(dx, dy));
        rp.fraction_bar_sp = rp.fraction_bar_sp.map(|s| s.translate(dx, dy));
        rp.denominator_bounds_sp = rp.denominator_bounds_sp.map(|r| r.translate(dx, dy));
    }
}

fn validate_fb(
    eid: u64,
    tick: u64,
    fb: &FiguredBassSpec,
    cfg: &HarmonyLayoutConfig,
) -> Result<(), HarmonySpecError> {
    if !fb.tasto_solo && fb.items.is_empty() {
        return Err(HarmonySpecError::EmptyHarmonyEvent(eid));
    }
    if let Some(et) = fb.extender_end_tick {
        if et <= tick {
            return Err(HarmonySpecError::InvalidExtenderRange(eid, tick, et));
        }
    }
    let (mut seen, mut prev) = (BTreeSet::new(), None::<u8>);
    for it in &fb.items {
        if let Some(iv) = it.interval {
            if iv == 0 || iv > 15 {
                return Err(HarmonySpecError::InvalidFigureInterval(eid, iv));
            }
            if !seen.insert(iv) {
                return Err(HarmonySpecError::DuplicateFigureInterval(eid, iv));
            }
        } else if it.accidental.is_none() {
            return Err(HarmonySpecError::EmptyHarmonyEvent(eid));
        }
        if cfg.slash_conflicts_with_explicit_accidental
            && it.slash_style != SlashStyle::None
            && it.accidental.is_some()
        {
            return Err(HarmonySpecError::ConflictingAccidentalAndSlash(
                eid,
                it.interval,
            ));
        }
        if let Some(t) = it.resolution_target {
            if !matches!(it.interval, Some(s) if t > 0 && t <= 15 && t != s) {
                return Err(HarmonySpecError::InvalidResolutionTarget(
                    eid,
                    it.interval,
                    t,
                ));
            }
        }
        let rank = it.effective_interval_rank();
        if cfg.figure_stack_order == FigureStackOrder::StrictDescending
            && matches!(prev, Some(u) if u < rank)
        {
            return Err(HarmonySpecError::UnsortedFigureStack(
                eid,
                match prev {
                    Some(u) => u,
                    None => 0,
                },
                rank,
            ));
        }
        prev = Some(rank);
    }
    Ok(())
}

fn validate_rn(
    eid: u64,
    tick: u64,
    rn: &RomanNumeralSpec,
    cfg: &HarmonyLayoutConfig,
) -> Result<(), HarmonySpecError> {
    if matches!(&rn.key_label, Some(kl) if kl.tonic_name.trim().is_empty()) {
        return Err(HarmonySpecError::InvalidKeyContext(
            eid,
            String::from("主音名称不能为空"),
        ));
    }
    if let Some(et) = rn.extender_end_tick {
        if et <= tick {
            return Err(HarmonySpecError::InvalidExtenderRange(eid, tick, et));
        }
    }
    if let InversionFigure::Custom(ds) = &rn.inversion {
        if let Some(&d) = ds.iter().find(|&&d| d == 0 || d > 15) {
            return Err(HarmonySpecError::InvalidFigureInterval(eid, d));
        }
    }
    if let Some(t) = &rn.applied_target {
        validate_applied(eid, t, cfg.max_applied_depth)?;
    }
    if let Some(sec) = &rn.pivot_secondary {
        validate_rn(eid, tick, sec, cfg)?;
    }
    Ok(())
}

fn validate_applied(eid: u64, t: &AppliedTargetSpec, max_d: usize) -> Result<(), HarmonySpecError> {
    let d = t.nesting_depth();
    if d > max_d {
        return Err(HarmonySpecError::AppliedDepthExceeded(eid, d, max_d));
    }
    if t.degree == RomanDegree::I && t.leading_accidental.is_none() && t.secondary_target.is_none()
    {
        return Err(HarmonySpecError::InvalidAppliedDenominator(
            eid,
            String::from("离调副属分母不应为无变音主和弦 I"),
        ));
    }
    if matches!(
        t.quality,
        ChordQuality::ItalianSixth | ChordQuality::FrenchSixth | ChordQuality::GermanSixth
    ) {
        return Err(HarmonySpecError::InvalidAppliedDenominator(
            eid,
            String::from("增六和弦不可作为离调副属分母"),
        ));
    }
    if let Some(i) = &t.secondary_target {
        validate_applied(eid, i, max_d)?;
    }
    Ok(())
}

fn build_fb(
    eid: u64,
    a: &BassNoteAnchor,
    tx: f64,
    fb: &FiguredBassSpec,
    cfg: &HarmonyLayoutConfig,
    diags: &mut Vec<HarmonyDiagnostic>,
) -> DraftEntry {
    let (rh, lead, agap) = (
        cfg.figure_font_height_sp,
        cfg.figure_stack_leading_sp,
        cfg.figure_font_height_sp * 0.12,
    );
    if fb.tasto_solo && fb.items.is_empty() {
        let w = measure_w("t.s.", rh);
        let mut it = empty_item(
            eid,
            a.anchor_id,
            HarmonyRowKind::FiguredBass,
            tx,
            w * 0.5,
            w,
            rh,
        );
        it.figure_glyphs.push(PositionedFigureGlyph {
            stack_index: 0,
            interval: None,
            formatted_text: String::from("t.s."),
            bounds_sp: RectSp::new(0.0, 0.0, w, rh),
            accidental_bounds_sp: None,
            slash_segment_sp: None,
        });
        it.detected_shorthand = Some(FiguredBassShorthand::Custom);
        return (it, a.tick, rh * 0.85, fb.extender_end_tick);
    }

    let ordered = match cfg.figure_stack_order {
        FigureStackOrder::AutoReorderDescending => {
            let c = fb.canonical_stack();
            if c != fb.items {
                diags.push(HarmonyDiagnostic {
                    severity: DiagnosticSeverity::Info,
                    event_id: Some(eid),
                    code: String::from("W77_FB_REORDERED"),
                    message: format!("和声事件 {} 的数字低音已按传统自上而下降序自动重排", eid),
                });
            }
            c
        }
        FigureStackOrder::StrictDescending => fb.items.clone(),
    };

    let (mut ml, mut mc, mut mr) = (0.0_f64, 0.0_f64, 0.0_f64);
    let mut rows_m = Vec::with_capacity(ordered.len());
    for row in &ordered {
        let bw = if row.parenthesized {
            row.parenthesis_style.pair().2
        } else {
            0.0
        };
        let lw = bw
            + match (row.accidental, row.accidental_placement) {
                (Some(ac), AccidentalPlacement::Leading) => ac.meta().1 + agap,
                _ => 0.0,
            };
        let cw = match row.interval {
            Some(n) => measure_w(&n.to_string(), rh),
            None => match row.accidental {
                Some(ac) => ac.meta().1,
                None => 0.5,
            },
        };
        let mut rw = bw
            + match row.slash_style {
                SlashStyle::SlashTrailing | SlashStyle::PlusTrailing => 0.42,
                _ => 0.0,
            };
        if let (Some(ac), AccidentalPlacement::Trailing) =
            (row.accidental, row.accidental_placement)
        {
            if row.interval.is_some() {
                rw += agap + ac.meta().1;
            }
        }
        if let Some(t) = row.resolution_target {
            rw += measure_w(&format!("-{}", t), rh);
        }
        ml = ml.max(lw);
        mc = mc.max(cw);
        mr = mr.max(rw);
        rows_m.push((lw, cw, rw, row.format_text()));
    }

    let cx0 = ml + mc * 0.5;
    let (mut glyphs, mut y) = (Vec::with_capacity(ordered.len()), 0.0_f64);
    for (idx, (row, (lw, cw, rw, txt))) in ordered.iter().zip(rows_m.into_iter()).enumerate() {
        let cx = cx0 - cw * 0.5;
        let ab = match (row.accidental, row.accidental_placement) {
            (Some(ac), AccidentalPlacement::Leading) => Some(RectSp::new(
                cx - agap - ac.meta().1,
                y + rh * 0.12,
                ac.meta().1,
                rh * 0.78,
            )),
            (Some(ac), AccidentalPlacement::Trailing) if row.interval.is_some() => Some(
                RectSp::new(cx + cw + agap, y + rh * 0.12, ac.meta().1, rh * 0.78),
            ),
            (Some(ac), AccidentalPlacement::Standalone) => {
                Some(RectSp::new(cx, y + rh * 0.10, ac.meta().1, rh * 0.80))
            }
            _ => None,
        };
        let ss = match row.slash_style {
            SlashStyle::None => None,
            SlashStyle::SlashThrough => Some(LineSegmentSp::new(
                cx - 0.10,
                y + rh * 0.82,
                cx + cw + 0.10,
                y + rh * 0.18,
                0.09,
            )),
            SlashStyle::BackslashThrough => Some(LineSegmentSp::new(
                cx - 0.10,
                y + rh * 0.18,
                cx + cw + 0.10,
                y + rh * 0.82,
                0.09,
            )),
            SlashStyle::SlashTrailing => Some(LineSegmentSp::new(
                cx + cw + 0.04,
                y + rh * 0.80,
                cx + cw + 0.34,
                y + rh * 0.20,
                0.09,
            )),
            SlashStyle::PlusTrailing => Some(LineSegmentSp::new(
                cx + cw + 0.06,
                y + rh * 0.50,
                cx + cw + 0.36,
                y + rh * 0.50,
                0.09,
            )),
        };
        glyphs.push(PositionedFigureGlyph {
            stack_index: idx,
            interval: row.interval,
            formatted_text: txt,
            bounds_sp: RectSp::new(cx - lw, y, lw + cw + rw, rh),
            accidental_bounds_sp: ab,
            slash_segment_sp: ss,
        });
        y += rh + lead;
    }
    let mut it = empty_item(
        eid,
        a.anchor_id,
        HarmonyRowKind::FiguredBass,
        tx,
        cx0,
        ml + mc + mr,
        if ordered.is_empty() { rh } else { y - lead },
    );
    it.figure_glyphs = glyphs;
    it.detected_shorthand = Some(fb.detect_shorthand());
    (it, a.tick, rh * 0.85, fb.extender_end_tick)
}

fn build_rn(
    eid: u64,
    a: &BassNoteAnchor,
    rk: HarmonyRowKind,
    tx: f64,
    rn: &RomanNumeralSpec,
    cfg: &HarmonyLayoutConfig,
) -> DraftEntry {
    let (rh, ih) = (cfg.roman_font_height_sp, cfg.roman_font_height_sp * 0.65);
    let key_w = match &rn.key_label {
        Some(k) => measure_w(&k.display_label(), rh),
        None => 0.0,
    };
    let pw = if rn.parenthesized {
        rn.parenthesis_style.pair().2
    } else {
        0.0
    };
    let core_w = measure_w(&rn.format_numerator_core(), rh);
    let inv_d = rn.inversion.stacked_digits();
    let inv_w = if inv_d.is_empty() {
        0.0
    } else {
        inv_d
            .iter()
            .map(|d| measure_w(&d.to_string(), ih))
            .fold(0.0_f64, f64::max)
            + 0.08
    };
    let inv_h = if inv_d.is_empty() {
        0.0
    } else {
        inv_d.len() as f64 * ih + inv_d.len().saturating_sub(1) as f64 * 0.08
    };
    let (nw, nh) = (core_w + inv_w, rh.max(inv_h));
    let bx = (if key_w > 0.0 { key_w + 0.28 } else { 0.0 }) + pw;

    let mut parts = PositionedRomanParts {
        key_prefix_bounds_sp: if key_w > 0.0 {
            Some(RectSp::new(0.0, 0.0, key_w, rh))
        } else {
            None
        },
        numerator_core_bounds_sp: RectSp::new(bx, 0.0, core_w, rh),
        inversion_bounds_sp: if inv_w > 0.0 {
            Some(RectSp::new(bx + core_w + 0.04, 0.0, inv_w - 0.04, inv_h))
        } else {
            None
        },
        fraction_bar_sp: None,
        denominator_bounds_sp: None,
        formatted_inline: rn.format_full_inline(),
    };

    let (tot_w, tot_h, opt_x) = match (&rn.applied_target, cfg.applied_layout_mode) {
        (Some(target), AppliedChordLayoutMode::StackedVertical) => {
            let (dh, pad, thk) = (rh * 0.92, 0.18, 0.11);
            let dw = measure_w(&target.format_text(), dh);
            let bw = nw.max(dw);
            let nx = bx + (bw - nw) * 0.5;
            let by = nh + pad;
            let dy = by + thk + pad;
            if let Some(kr) = &mut parts.key_prefix_bounds_sp {
                kr.y_sp = (nh - rh) * 0.5;
            }
            parts.numerator_core_bounds_sp = RectSp::new(nx, 0.0, core_w, rh);
            if inv_w > 0.0 {
                parts.inversion_bounds_sp =
                    Some(RectSp::new(nx + core_w + 0.04, 0.0, inv_w - 0.04, inv_h));
            }
            parts.fraction_bar_sp = Some(LineSegmentSp::new(bx, by, bx + bw, by, thk));
            parts.denominator_bounds_sp = Some(RectSp::new(bx + (bw - dw) * 0.5, dy, dw, dh));
            (bx + bw + pw, dy + dh, bx + bw * 0.5)
        }
        (Some(target), AppliedChordLayoutMode::InlineSlash) => {
            let dw = measure_w(&target.format_text(), rh);
            let dx = bx + nw + measure_w("/", rh);
            parts.denominator_bounds_sp = Some(RectSp::new(dx, 0.0, dw, rh));
            (
                dx + dw + pw,
                nh,
                parts.numerator_core_bounds_sp.center_x_sp(),
            )
        }
        (None, _) => (
            bx + nw + pw,
            nh,
            parts.numerator_core_bounds_sp.center_x_sp(),
        ),
    };

    let mut it = empty_item(eid, a.anchor_id, rk, tx, opt_x, tot_w, tot_h);
    it.roman_parts = Some(parts);
    (it, a.tick, rh * 0.85, rn.extender_end_tick)
}

fn build_nct(
    eid: u64,
    a: &BassNoteAnchor,
    tx: f64,
    rn: &RomanNumeralSpec,
    cfg: &HarmonyLayoutConfig,
) -> DraftEntry {
    let nct_labels: Vec<String> = rn.non_chord_tones.iter().map(|n| n.format_text()).collect();
    let cadence_label = rn.cadence.map(|c| String::from(c.short_tag()));
    let mut tok = nct_labels.clone();
    if let Some(c) = &cadence_label {
        tok.push(c.clone());
    }
    let h = cfg.nct_font_height_sp;
    let w = measure_w(&tok.join(" "), h).max(0.6);
    let mut it = empty_item(
        eid,
        a.anchor_id,
        HarmonyRowKind::NonChordToneAndCadence,
        tx,
        w * 0.5,
        w,
        h,
    );
    it.nct_labels = nct_labels;
    it.cadence_label = cadence_label;
    (it, a.tick, h * 0.85, None)
}

fn build_extender(
    st: u64,
    et: u64,
    b: &RectSp,
    base_y: f64,
    t2x: &BTreeMap<u64, f64>,
    rmax: f64,
) -> PositionedExtenderLine {
    let x1 = b.right_sp() + 0.22;
    let mut tx2 = rmax;
    for (&tk, &x) in t2x {
        if tk >= et {
            tx2 = x;
            break;
        }
    }
    let x2 = tx2.min(rmax).max(x1 + 0.35);
    PositionedExtenderLine {
        start_tick: st,
        end_tick: et,
        segment_sp: LineSegmentSp::new(x1, base_y, x2, base_y, 0.10),
    }
}

fn validate_config(c: &HarmonyLayoutConfig) -> Result<(), HarmonySpecError> {
    let checks = [
        ("谱表避让间距", c.staff_clearance_sp),
        ("歌词避让间距", c.lyric_clearance_sp),
        ("行间垂直间距", c.inter_row_gap_sp),
        ("最小水平间距", c.min_horizontal_gap_sp),
        ("数字低音字高", c.figure_font_height_sp),
        ("数字堆叠行距", c.figure_stack_leading_sp),
        ("罗马数字字高", c.roman_font_height_sp),
        ("和弦外音字高", c.nct_font_height_sp),
        ("列宽提示阈值", c.max_horizontal_shift_before_column_hint_sp),
    ];
    for (n, v) in checks {
        if !v.is_finite() || v <= 0.0 {
            return Err(HarmonySpecError::InvalidConfig(format!(
                "{}必须为大于 0 的有限数",
                n
            )));
        }
    }
    if c.max_applied_depth == 0 || c.max_applied_depth > 4 {
        return Err(HarmonySpecError::InvalidConfig(String::from(
            "离调副属最大嵌套深度必须在 1..=4 之间",
        )));
    }
    if c.row_order.is_empty() {
        return Err(HarmonySpecError::InvalidConfig(String::from(
            "和声分析行序列表不能为空",
        )));
    }
    let mut seen = BTreeSet::new();
    for &r in &c.row_order {
        if !seen.insert(r) {
            return Err(HarmonySpecError::InvalidConfig(format!(
                "存在重复行：{}",
                r.meta().0
            )));
        }
    }
    Ok(())
}

fn measure_w(text: &str, h: f64) -> f64 {
    let u: f64 = text
        .chars()
        .map(|ch| match ch {
            'I' | 'i' | 'l' | ':' | '.' | '/' | '\\' | '(' | ')' | '[' | ']' => 0.36,
            ' ' | '-' => 0.32,
            'V' | 'v' | 'X' | 'x' | 'N' | 'M' | 'W' => 0.68,
            '°' | 'ø' | '+' | '#' | 'b' | '♮' => 0.52,
            '0'..='9' => 0.56,
            _ => 0.60,
        })
        .sum();
    u * h
}

fn compute_audit(
    items: &[PositionedHarmonyItem],
    rows: &[RowBaselineLayout],
    anchors: &[BassNoteAnchor],
    cfg: &HarmonyLayoutConfig,
) -> HarmonyCollisionAudit {
    let mut by_row: BTreeMap<HarmonyRowKind, Vec<&PositionedHarmonyItem>> = BTreeMap::new();
    for it in items {
        by_row.entry(it.row_kind).or_default().push(it);
    }
    let (mut intra, mut min_h) = (0usize, None::<f64>);
    for list in by_row.values_mut() {
        list.sort_by(
            |a, b| match a.bounds_sp.x_sp.partial_cmp(&b.bounds_sp.x_sp) {
                Some(o) => o,
                None => Ordering::Equal,
            },
        );
        for p in list.windows(2) {
            if p[0].bounds_sp.intersects(&p[1].bounds_sp) {
                intra += 1;
            }
            let g = p[0].bounds_sp.horizontal_gap_sp(&p[1].bounds_sp);
            min_h = Some(match min_h {
                Some(c) => c.min(g),
                None => g,
            });
        }
    }
    let (mut inter, mut min_v) = (0usize, None::<f64>);
    for p in rows.windows(2) {
        let g = p[1].top_y_sp - p[0].bottom_y_sp;
        if g < -1.0e-9 {
            inter += 1;
        }
        min_v = Some(match min_v {
            Some(c) => c.min(g),
            None => g,
        });
    }
    let floors: BTreeMap<u64, f64> = anchors
        .iter()
        .map(|a| (a.anchor_id, anchor_floor(a, cfg)))
        .collect();
    let viol = items
        .iter()
        .filter(
            |it| matches!(floors.get(&it.anchor_id), Some(&fy) if it.bounds_sp.y_sp + 1.0e-9 < fy),
        )
        .count();
    HarmonyCollisionAudit {
        intra_row_overlaps: intra,
        inter_row_overlaps: inter,
        staff_or_lyric_violations: viol,
        min_observed_horizontal_gap_sp: min_h,
        min_observed_vertical_gap_sp: min_v,
    }
}

fn fnv_mix(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn compute_fingerprint(
    sys_id: &str,
    rows: &[RowBaselineLayout],
    items: &[PositionedHarmonyItem],
) -> u64 {
    let mut h = fnv_mix(0xcbf2_9ce4_8422_2325, sys_id.as_bytes());
    for r in rows {
        h = fnv_mix(h, r.row_kind.meta().1.as_bytes());
        for v in [r.top_y_sp, r.baseline_y_sp, r.bottom_y_sp] {
            h = fnv_mix(h, &((v * 10_000.0).round() as i64).to_le_bytes());
        }
    }
    for it in items {
        h = fnv_mix(h, &it.event_id.to_le_bytes());
        h = fnv_mix(h, &it.anchor_id.to_le_bytes());
        h = fnv_mix(h, it.row_kind.meta().1.as_bytes());
        for v in [
            it.bounds_sp.x_sp,
            it.bounds_sp.y_sp,
            it.bounds_sp.width_sp,
            it.bounds_sp.height_sp,
            it.optical_center_x_sp,
        ] {
            h = fnv_mix(h, &((v * 10_000.0).round() as i64).to_le_bytes());
        }
        h = fnv_mix(h, item_label(it).as_bytes());
    }
    h
}

#[cfg(test)]
mod tests;
