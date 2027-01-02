use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_REHEARSAL_MARKS: usize = 4096;
const MAX_NUMBERING_REGIONS: usize = 512;
const MAX_MEASURE_COUNT: u32 = 100_000;
const MAX_LABEL_LEN: usize = 64;
const DEFAULT_THIN_LINE_SP: f64 = 0.16;
const DEFAULT_THICK_LINE_SP: f64 = 0.50;
const DEFAULT_DOUBLE_GAP_SP: f64 = 0.42;
const DEFAULT_REPEAT_DOT_RADIUS_SP: f64 = 0.22;
const DEFAULT_REPEAT_DOT_OFFSET_SP: f64 = 0.40;
const DEFAULT_DASH_LENGTH_SP: f64 = 0.50;
const DEFAULT_DASH_GAP_SP: f64 = 0.40;
const DEFAULT_WING_LENGTH_SP: f64 = 0.65;
const DEFAULT_BARLINE_PADDING_SP: f64 = 0.35;
const DEFAULT_REHEARSAL_FONT_PT: f64 = 12.0;
const DEFAULT_MEASURE_NUM_FONT_PT: f64 = 8.5;
const DEFAULT_REHEARSAL_PADDING_SP: f64 = 0.45;
const DEFAULT_REHEARSAL_LINE_WIDTH_SP: f64 = 0.18;
const DEFAULT_CHAR_WIDTH_RATIO: f64 = 0.62;
const DEFAULT_MIN_COLLISION_GAP_SP: f64 = 0.30;
const DEFAULT_VERTICAL_LIFT_STEP_SP: f64 = 0.45;
const MAX_COLLISION_ITERATIONS: usize = 8;
const FNV1A_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV1A_PRIME: u64 = 1099511628211;
const PT_PER_SP: f64 = 4.9606;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MeasureIndex(pub u32);

impl MeasureIndex {
    pub fn new(raw: u32) -> Self {
        Self(raw)
    }

    pub fn value(self) -> u32 {
        self.0
    }

    pub fn offset(self, delta: u32) -> Option<Self> {
        self.0.checked_add(delta).map(Self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RehearsalMarkId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NumberingRegionId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BarlineId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SystemId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StaffGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PartId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RehearsalSpecErrorKind {
    InvalidMeasureIndex,
    InvalidMeasureCount,
    RehearsalSequenceOverflow,
    DuplicateRehearsalAnchor,
    RehearsalMarkNotFound,
    InvalidLabelFormat,
    InvalidNumberingRegion,
    OverlappingRegion,
    RegionNotFound,
    InvalidBreakRule,
    InvalidBarlineSpan,
    BarlineNotFound,
    InvalidSystemSpan,
    InvalidParameter,
    SnapshotCorrupted,
    ChecksumMismatch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehearsalSpecError {
    pub kind: RehearsalSpecErrorKind,
    pub message: String,
    pub measure_index: Option<u32>,
}

impl RehearsalSpecError {
    pub fn new(kind: RehearsalSpecErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            measure_index: None,
        }
    }

    pub fn at_measure(
        kind: RehearsalSpecErrorKind,
        measure: MeasureIndex,
        message: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            message: message.into(),
            measure_index: Some(measure.0),
        }
    }
}

impl fmt::Display for RehearsalSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.measure_index {
            Some(idx) => write!(
                f,
                "第 {} 小节规则错误：{}",
                idx.saturating_add(1),
                self.message
            ),
            None => write!(f, "排练与小节排版规则错误：{}", self.message),
        }
    }
}

impl std::error::Error for RehearsalSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditIssue {
    pub severity: AuditSeverity,
    pub code: String,
    pub measure: Option<MeasureIndex>,
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RehearsalAuditReport {
    pub issues: Vec<AuditIssue>,
}

impl RehearsalAuditReport {
    pub fn push(
        &mut self,
        severity: AuditSeverity,
        code: impl Into<String>,
        measure: Option<MeasureIndex>,
        message: impl Into<String>,
    ) {
        self.issues.push(AuditIssue {
            severity,
            code: code.into(),
            measure,
            message: message.into(),
        });
    }

    pub fn count_by_severity(&self, severity: AuditSeverity) -> usize {
        self.issues
            .iter()
            .filter(|item| item.severity == severity)
            .count()
    }

    pub fn has_errors(&self) -> bool {
        self.issues
            .iter()
            .any(|item| item.severity == AuditSeverity::Error)
    }

    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RehearsalSequenceStyle {
    Letters,
    LettersSkipIO,
    LettersDoubled,
    Numbers,
    MeasureNumbers,
    PrefixLetters { prefix: String },
    PrefixNumbers { prefix: String },
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RehearsalEnclosure {
    None,
    Box,
    Circle,
    RoundedBox,
    Diamond,
    Underline,
}

impl RehearsalEnclosure {
    pub fn extra_width_sp(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Underline => 0.20,
            Self::Box | Self::RoundedBox => 0.90,
            Self::Circle => 1.25,
            Self::Diamond => 1.45,
        }
    }

    pub fn extra_height_sp(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Underline => 0.25,
            Self::Box | Self::RoundedBox => 0.80,
            Self::Circle => 1.15,
            Self::Diamond => 1.35,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RehearsalPlacementRule {
    TopStaffOnly,
    AboveBracketGroups,
    EverySystemTopAndBottom,
    VocalAndTop,
    SelectedParts(BTreeSet<PartId>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct RehearsalSequenceConfig {
    pub style: RehearsalSequenceStyle,
    pub start_index: u32,
    pub enclosure: RehearsalEnclosure,
    pub placement: RehearsalPlacementRule,
    pub auto_resequence: bool,
    pub min_gap_measures: u32,
    pub allow_on_pickup_measure: bool,
    pub default_font_size_pt: f64,
    pub default_padding_sp: f64,
    pub line_width_sp: f64,
}

impl Default for RehearsalSequenceConfig {
    fn default() -> Self {
        Self {
            style: RehearsalSequenceStyle::LettersSkipIO,
            start_index: 0,
            enclosure: RehearsalEnclosure::Box,
            placement: RehearsalPlacementRule::TopStaffOnly,
            auto_resequence: true,
            min_gap_measures: 2,
            allow_on_pickup_measure: false,
            default_font_size_pt: DEFAULT_REHEARSAL_FONT_PT,
            default_padding_sp: DEFAULT_REHEARSAL_PADDING_SP,
            line_width_sp: DEFAULT_REHEARSAL_LINE_WIDTH_SP,
        }
    }
}

impl RehearsalSequenceConfig {
    pub fn validate(&self) -> Result<(), RehearsalSpecError> {
        if !self.default_font_size_pt.is_finite()
            || self.default_font_size_pt < 4.0
            || self.default_font_size_pt > 72.0
        {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidParameter,
                "排练记号字号必须位于 4.0 到 72.0 pt 之间",
            ));
        }
        if !self.default_padding_sp.is_finite() || self.default_padding_sp < 0.0 {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidParameter,
                "排练记号内边距必须为非负有限值",
            ));
        }
        if !self.line_width_sp.is_finite() || self.line_width_sp <= 0.0 {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidParameter,
                "排练记号边框线宽必须为正有限值",
            ));
        }
        if let RehearsalSequenceStyle::PrefixLetters { prefix }
        | RehearsalSequenceStyle::PrefixNumbers { prefix } = &self.style
        {
            validate_label_text(prefix, true)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RehearsalMarkSpec {
    pub id: RehearsalMarkId,
    pub measure: MeasureIndex,
    pub custom_label: Option<String>,
    pub resolved_label: String,
    pub enclosure: RehearsalEnclosure,
    pub is_manual_override: bool,
    pub suppress_measure_number: bool,
    pub priority: u8,
    pub section_name: Option<String>,
    pub vertical_offset_sp: f64,
    pub font_size_pt: f64,
}

impl RehearsalMarkSpec {
    pub fn estimated_width_sp(&self, padding_sp: f64) -> f64 {
        let char_count = self.resolved_label.chars().count().max(1) as f64;
        let glyph_height_sp = self.font_size_pt / PT_PER_SP;
        let text_w = char_count * glyph_height_sp * DEFAULT_CHAR_WIDTH_RATIO;
        text_w + padding_sp * 2.0 + self.enclosure.extra_width_sp()
    }

    pub fn estimated_height_sp(&self, padding_sp: f64) -> f64 {
        let glyph_height_sp = self.font_size_pt / PT_PER_SP;
        glyph_height_sp + padding_sp * 2.0 + self.enclosure.extra_height_sp()
    }
}

fn validate_label_text(text: &str, allow_empty: bool) -> Result<(), RehearsalSpecError> {
    if !allow_empty && text.trim().is_empty() {
        return Err(RehearsalSpecError::new(
            RehearsalSpecErrorKind::InvalidLabelFormat,
            "标记文本不能为空白字符",
        ));
    }
    if text.chars().count() > MAX_LABEL_LEN {
        return Err(RehearsalSpecError::new(
            RehearsalSpecErrorKind::InvalidLabelFormat,
            "标记文本长度超出上限 64 个字符",
        ));
    }
    if text.chars().any(|ch| ch.is_control()) {
        return Err(RehearsalSpecError::new(
            RehearsalSpecErrorKind::InvalidLabelFormat,
            "标记文本不能包含控制字符",
        ));
    }
    Ok(())
}

pub fn format_letter_sequence(index: u32, skip_io: bool, doubled: bool) -> String {
    let alphabet: Vec<char> = ('A'..='Z')
        .filter(|ch| !skip_io || (*ch != 'I' && *ch != 'O'))
        .collect();
    let base = alphabet.len() as u32;
    if base == 0 {
        return String::from("A");
    }
    if doubled {
        let repeat_count = (index / base) as usize + 1;
        let letter_idx = (index % base) as usize;
        let ch = alphabet.get(letter_idx).copied().unwrap_or('A');
        return std::iter::repeat_n(ch, repeat_count).collect();
    }
    let mut n = u64::from(index);
    let mut digits = Vec::new();
    let base64 = u64::from(base);
    loop {
        let rem = (n % base64) as usize;
        let ch = alphabet.get(rem).copied().unwrap_or('A');
        digits.push(ch);
        if n < base64 {
            break;
        }
        n = n / base64 - 1;
    }
    digits.reverse();
    digits.into_iter().collect()
}

pub fn to_roman_numeral(value: u32, uppercase: bool) -> Result<String, RehearsalSpecError> {
    if value == 0 || value > 3999 {
        return Err(RehearsalSpecError::new(
            RehearsalSpecErrorKind::InvalidParameter,
            "罗马数字仅支持 1 到 3999 之间的整数",
        ));
    }
    let table: [(u32, &str); 13] = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut rem = value;
    let mut out = String::new();
    for (num, sym) in table {
        while rem >= num {
            out.push_str(sym);
            rem -= num;
        }
    }
    if uppercase {
        Ok(out)
    } else {
        Ok(out.to_ascii_lowercase())
    }
}

pub fn format_rehearsal_label(
    style: &RehearsalSequenceStyle,
    seq_index: u32,
    measure_display: Option<&str>,
    custom_label: Option<&str>,
) -> String {
    if let Some(custom) = custom_label {
        return custom.to_string();
    }
    match style {
        RehearsalSequenceStyle::Letters => format_letter_sequence(seq_index, false, false),
        RehearsalSequenceStyle::LettersSkipIO => format_letter_sequence(seq_index, true, false),
        RehearsalSequenceStyle::LettersDoubled => format_letter_sequence(seq_index, false, true),
        RehearsalSequenceStyle::Numbers => seq_index.saturating_add(1).to_string(),
        RehearsalSequenceStyle::MeasureNumbers => measure_display
            .map(|s| s.to_string())
            .unwrap_or_else(|| seq_index.saturating_add(1).to_string()),
        RehearsalSequenceStyle::PrefixLetters { prefix } => {
            format!("{prefix}{}", format_letter_sequence(seq_index, true, false))
        }
        RehearsalSequenceStyle::PrefixNumbers { prefix } => {
            format!("{prefix}{}", seq_index.saturating_add(1))
        }
        RehearsalSequenceStyle::Custom => format_letter_sequence(seq_index, true, false),
    }
}

#[derive(Debug, Clone)]
pub struct RehearsalSequenceEngine {
    config: RehearsalSequenceConfig,
    marks_by_measure: BTreeMap<MeasureIndex, RehearsalMarkSpec>,
    next_id: u64,
}

impl RehearsalSequenceEngine {
    pub fn new(config: RehearsalSequenceConfig) -> Result<Self, RehearsalSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            marks_by_measure: BTreeMap::new(),
            next_id: 1,
        })
    }

    pub fn config(&self) -> &RehearsalSequenceConfig {
        &self.config
    }

    pub fn set_config(
        &mut self,
        config: RehearsalSequenceConfig,
        measure_labels: &BTreeMap<MeasureIndex, String>,
    ) -> Result<(), RehearsalSpecError> {
        config.validate()?;
        self.config = config;
        if self.config.auto_resequence {
            self.resequence(measure_labels);
        }
        Ok(())
    }

    pub fn marks(&self) -> &BTreeMap<MeasureIndex, RehearsalMarkSpec> {
        &self.marks_by_measure
    }

    pub fn add_mark(
        &mut self,
        measure: MeasureIndex,
        custom_label: Option<String>,
        section_name: Option<String>,
        measure_labels: &BTreeMap<MeasureIndex, String>,
    ) -> Result<RehearsalMarkId, RehearsalSpecError> {
        if self.marks_by_measure.len() >= MAX_REHEARSAL_MARKS {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::RehearsalSequenceOverflow,
                "排练记号数量已达上限 4096 个",
            ));
        }
        if self.marks_by_measure.contains_key(&measure) {
            return Err(RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::DuplicateRehearsalAnchor,
                measure,
                "该小节已存在排练记号，请先移除或使用修改接口",
            ));
        }
        if let Some(ref label) = custom_label {
            validate_label_text(label, false)?;
        }
        if let Some(ref section) = section_name {
            validate_label_text(section, false)?;
        }
        let id = RehearsalMarkId(self.next_id);
        self.next_id = self.next_id.saturating_add(1);
        let is_manual = custom_label.is_some();
        let spec = RehearsalMarkSpec {
            id,
            measure,
            custom_label,
            resolved_label: String::new(),
            enclosure: self.config.enclosure,
            is_manual_override: is_manual,
            suppress_measure_number: true,
            priority: 100,
            section_name,
            vertical_offset_sp: 0.0,
            font_size_pt: self.config.default_font_size_pt,
        };
        self.marks_by_measure.insert(measure, spec);
        self.resequence(measure_labels);
        Ok(id)
    }

    pub fn remove_mark_at(
        &mut self,
        measure: MeasureIndex,
        measure_labels: &BTreeMap<MeasureIndex, String>,
    ) -> Result<RehearsalMarkSpec, RehearsalSpecError> {
        let removed = self.marks_by_measure.remove(&measure).ok_or_else(|| {
            RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::RehearsalMarkNotFound,
                measure,
                "未在该小节找到可移除的排练记号",
            )
        })?;
        if self.config.auto_resequence {
            self.resequence(measure_labels);
        }
        Ok(removed)
    }

    pub fn move_mark(
        &mut self,
        from: MeasureIndex,
        to: MeasureIndex,
        measure_labels: &BTreeMap<MeasureIndex, String>,
    ) -> Result<(), RehearsalSpecError> {
        if from == to {
            return Ok(());
        }
        if self.marks_by_measure.contains_key(&to) {
            return Err(RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::DuplicateRehearsalAnchor,
                to,
                "目标小节已存在排练记号，无法移动覆盖",
            ));
        }
        let mut mark = self.marks_by_measure.remove(&from).ok_or_else(|| {
            RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::RehearsalMarkNotFound,
                from,
                "源小节不存在排练记号，无法移动",
            )
        })?;
        mark.measure = to;
        self.marks_by_measure.insert(to, mark);
        if self.config.auto_resequence {
            self.resequence(measure_labels);
        }
        Ok(())
    }

    pub fn set_custom_label(
        &mut self,
        measure: MeasureIndex,
        label: String,
        measure_labels: &BTreeMap<MeasureIndex, String>,
    ) -> Result<(), RehearsalSpecError> {
        validate_label_text(&label, false)?;
        let mark = self.marks_by_measure.get_mut(&measure).ok_or_else(|| {
            RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::RehearsalMarkNotFound,
                measure,
                "目标小节不存在排练记号，无法设置自定义标签",
            )
        })?;
        mark.custom_label = Some(label);
        mark.is_manual_override = true;
        self.resequence(measure_labels);
        Ok(())
    }

    pub fn clear_manual_override(
        &mut self,
        measure: MeasureIndex,
        measure_labels: &BTreeMap<MeasureIndex, String>,
    ) -> Result<(), RehearsalSpecError> {
        let mark = self.marks_by_measure.get_mut(&measure).ok_or_else(|| {
            RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::RehearsalMarkNotFound,
                measure,
                "目标小节不存在排练记号，无法清除手动覆盖",
            )
        })?;
        mark.custom_label = None;
        mark.is_manual_override = false;
        self.resequence(measure_labels);
        Ok(())
    }

    pub fn resequence(&mut self, measure_labels: &BTreeMap<MeasureIndex, String>) {
        let mut seq = self.config.start_index;
        for (measure, mark) in self.marks_by_measure.iter_mut() {
            let measure_display = measure_labels.get(measure).map(|s| s.as_str());
            if mark.is_manual_override {
                mark.resolved_label = format_rehearsal_label(
                    &self.config.style,
                    seq,
                    measure_display,
                    mark.custom_label.as_deref(),
                );
            } else {
                mark.resolved_label =
                    format_rehearsal_label(&self.config.style, seq, measure_display, None);
                seq = seq.saturating_add(1);
            }
        }
    }

    pub fn shift_on_insert_measures(
        &mut self,
        at: MeasureIndex,
        count: u32,
        measure_labels: &BTreeMap<MeasureIndex, String>,
    ) {
        if count == 0 {
            return;
        }
        let mut updated = BTreeMap::new();
        for (measure, mut mark) in std::mem::take(&mut self.marks_by_measure) {
            if measure.0 >= at.0 {
                let next_idx = MeasureIndex(measure.0.saturating_add(count));
                mark.measure = next_idx;
                updated.insert(next_idx, mark);
            } else {
                updated.insert(measure, mark);
            }
        }
        self.marks_by_measure = updated;
        if self.config.auto_resequence {
            self.resequence(measure_labels);
        }
    }

    pub fn shift_on_delete_measures(
        &mut self,
        at: MeasureIndex,
        count: u32,
        measure_labels: &BTreeMap<MeasureIndex, String>,
    ) -> usize {
        if count == 0 {
            return 0;
        }
        let end = at.0.saturating_add(count);
        let mut updated = BTreeMap::new();
        let mut removed = 0usize;
        for (measure, mut mark) in std::mem::take(&mut self.marks_by_measure) {
            if measure.0 < at.0 {
                updated.insert(measure, mark);
            } else if measure.0 >= end {
                let next_idx = MeasureIndex(measure.0.saturating_sub(count));
                mark.measure = next_idx;
                updated.insert(next_idx, mark);
            } else {
                removed = removed.saturating_add(1);
            }
        }
        self.marks_by_measure = updated;
        if self.config.auto_resequence {
            self.resequence(measure_labels);
        }
        removed
    }

    pub fn anchor_set(&self) -> BTreeSet<MeasureIndex> {
        self.marks_by_measure.keys().copied().collect()
    }

    pub fn audit(
        &self,
        pickup_measures: &BTreeSet<MeasureIndex>,
        report: &mut RehearsalAuditReport,
    ) {
        let mut prev_measure: Option<MeasureIndex> = None;
        let mut seen_labels: BTreeMap<String, MeasureIndex> = BTreeMap::new();
        for (measure, mark) in &self.marks_by_measure {
            if !self.config.allow_on_pickup_measure && pickup_measures.contains(measure) {
                report.push(
                    AuditSeverity::Warning,
                    "REH_ON_PICKUP",
                    Some(*measure),
                    "弱起小节上放置了排练记号，通常建议移至首个完整小节",
                );
            }
            if let Some(prev) = prev_measure
                && measure.0.saturating_sub(prev.0) < self.config.min_gap_measures
            {
                report.push(
                    AuditSeverity::Warning,
                    "REH_TOO_CLOSE",
                    Some(*measure),
                    format!(
                        "排练记号 {} 与前一排练记号间距小于 {} 小节",
                        mark.resolved_label, self.config.min_gap_measures
                    ),
                );
            }
            if let Some(first_measure) = seen_labels.get(&mark.resolved_label) {
                report.push(
                    AuditSeverity::Error,
                    "REH_DUP_LABEL",
                    Some(*measure),
                    format!(
                        "排练记号标签 {} 与第 {} 小节重复",
                        mark.resolved_label,
                        first_measure.0.saturating_add(1)
                    ),
                );
            } else {
                seen_labels.insert(mark.resolved_label.clone(), *measure);
            }
            prev_measure = Some(*measure);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureNumberFormat {
    Arabic,
    RomanUpper,
    RomanLower,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureNumberVisibility {
    StartOfSystem,
    EveryN(u32),
    EveryMeasure,
    Hidden,
    MultiBarRestOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureNumberPlacement {
    AboveTopStaff,
    BelowBottomStaff,
    CenteredInBar,
    AboveBarline,
    BelowEveryStaffGroup,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MeasureNumberRegion {
    pub id: NumberingRegionId,
    pub name: String,
    pub start_measure: MeasureIndex,
    pub end_measure: MeasureIndex,
    pub start_number: u32,
    pub prefix: String,
    pub suffix: String,
    pub format: MeasureNumberFormat,
    pub visibility: MeasureNumberVisibility,
    pub placement: MeasureNumberPlacement,
    pub show_on_first_measure_of_region: bool,
    pub show_on_pickup_measure: bool,
    pub count_pickup_as_zero: bool,
    pub include_in_total_bars: bool,
    pub enclosure: RehearsalEnclosure,
    pub font_size_pt: f64,
    pub vertical_offset_sp: f64,
}

impl MeasureNumberRegion {
    pub fn default_region(
        id: NumberingRegionId,
        total_measures: u32,
    ) -> Result<Self, RehearsalSpecError> {
        if total_measures == 0 || total_measures > MAX_MEASURE_COUNT {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidMeasureCount,
                "小节总数必须位于 1 到 100000 之间",
            ));
        }
        Ok(Self {
            id,
            name: String::from("主分区"),
            start_measure: MeasureIndex(0),
            end_measure: MeasureIndex(total_measures.saturating_sub(1)),
            start_number: 1,
            prefix: String::new(),
            suffix: String::new(),
            format: MeasureNumberFormat::Arabic,
            visibility: MeasureNumberVisibility::StartOfSystem,
            placement: MeasureNumberPlacement::AboveTopStaff,
            show_on_first_measure_of_region: false,
            show_on_pickup_measure: false,
            count_pickup_as_zero: true,
            include_in_total_bars: true,
            enclosure: RehearsalEnclosure::None,
            font_size_pt: DEFAULT_MEASURE_NUM_FONT_PT,
            vertical_offset_sp: 0.0,
        })
    }

    pub fn validate(&self) -> Result<(), RehearsalSpecError> {
        if self.start_measure.0 > self.end_measure.0 {
            return Err(RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::InvalidNumberingRegion,
                self.start_measure,
                "小节号分区的起始小节不能大于结束小节",
            ));
        }
        if self.end_measure.0 >= MAX_MEASURE_COUNT {
            return Err(RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::InvalidMeasureIndex,
                self.end_measure,
                "小节号分区结束索引超出最大允许小节数 100000",
            ));
        }
        if matches!(self.visibility, MeasureNumberVisibility::EveryN(0)) {
            return Err(RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::InvalidParameter,
                self.start_measure,
                "每隔 N 小节显示规则中的 N 必须大于 0",
            ));
        }
        if !self.font_size_pt.is_finite() || self.font_size_pt < 4.0 || self.font_size_pt > 36.0 {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidParameter,
                "小节号字号必须位于 4.0 到 36.0 pt 之间",
            ));
        }
        validate_label_text(&self.name, false)?;
        validate_label_text(&self.prefix, true)?;
        validate_label_text(&self.suffix, true)?;
        Ok(())
    }

    pub fn contains(&self, measure: MeasureIndex) -> bool {
        measure.0 >= self.start_measure.0 && measure.0 <= self.end_measure.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkippedMeasureRule {
    ExcludedFromCount,
    PickupMeasure,
    SubMeasureSuffix { suffix: String },
    CutJumpTo { next_number: u32 },
    RepeatedRangeLabel { range_end_number: u32 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureNumberBreak {
    pub measure: MeasureIndex,
    pub rule: SkippedMeasureRule,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedMeasureNumber {
    pub measure: MeasureIndex,
    pub display_text: String,
    pub numeric_value: Option<u32>,
    pub is_visible: bool,
    pub is_excluded: bool,
    pub is_suppressed_by_rehearsal: bool,
    pub region_id: NumberingRegionId,
    pub multi_bar_rest_span_end: Option<String>,
    pub enclosure: RehearsalEnclosure,
    pub placement: MeasureNumberPlacement,
}

#[derive(Debug, Clone)]
pub struct MeasureNumberResolver {
    regions: BTreeMap<MeasureIndex, MeasureNumberRegion>,
    breaks: BTreeMap<MeasureIndex, MeasureNumberBreak>,
    suppress_when_rehearsal_present: bool,
    next_region_id: u32,
}

impl Default for MeasureNumberResolver {
    fn default() -> Self {
        Self::new(true)
    }
}

impl MeasureNumberResolver {
    pub fn new(suppress_when_rehearsal_present: bool) -> Self {
        Self {
            regions: BTreeMap::new(),
            breaks: BTreeMap::new(),
            suppress_when_rehearsal_present,
            next_region_id: 1,
        }
    }

    pub fn regions(&self) -> &BTreeMap<MeasureIndex, MeasureNumberRegion> {
        &self.regions
    }

    pub fn breaks(&self) -> &BTreeMap<MeasureIndex, MeasureNumberBreak> {
        &self.breaks
    }

    pub fn allocate_region_id(&mut self) -> NumberingRegionId {
        let id = NumberingRegionId(self.next_region_id);
        self.next_region_id = self.next_region_id.saturating_add(1);
        id
    }

    pub fn add_region(&mut self, region: MeasureNumberRegion) -> Result<(), RehearsalSpecError> {
        region.validate()?;
        if self.regions.len() >= MAX_NUMBERING_REGIONS {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidNumberingRegion,
                "小节号分区数量已达上限 512 个",
            ));
        }
        for existing in self.regions.values() {
            let overlaps = region.start_measure.0 <= existing.end_measure.0
                && existing.start_measure.0 <= region.end_measure.0;
            if overlaps {
                return Err(RehearsalSpecError::at_measure(
                    RehearsalSpecErrorKind::OverlappingRegion,
                    region.start_measure,
                    format!("新分区与既有分区 {} 存在小节范围重叠", existing.name),
                ));
            }
        }
        if region.id.0 >= self.next_region_id {
            self.next_region_id = region.id.0.saturating_add(1);
        }
        self.regions.insert(region.start_measure, region);
        Ok(())
    }

    pub fn remove_region(
        &mut self,
        start_measure: MeasureIndex,
    ) -> Result<MeasureNumberRegion, RehearsalSpecError> {
        self.regions.remove(&start_measure).ok_or_else(|| {
            RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::RegionNotFound,
                start_measure,
                "未找到起始于该小节的小节号分区",
            )
        })
    }

    pub fn split_region_at(
        &mut self,
        split_measure: MeasureIndex,
        right_start_number: u32,
        right_name: impl Into<String>,
    ) -> Result<NumberingRegionId, RehearsalSpecError> {
        let owner_key = self
            .regions
            .iter()
            .find(|(_, reg)| reg.contains(split_measure))
            .map(|(k, _)| *k)
            .ok_or_else(|| {
                RehearsalSpecError::at_measure(
                    RehearsalSpecErrorKind::RegionNotFound,
                    split_measure,
                    "未找到包含该拆分点的小节号分区",
                )
            })?;
        if owner_key == split_measure {
            return Err(RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::InvalidNumberingRegion,
                split_measure,
                "拆分点不能位于分区首小节",
            ));
        }
        let new_id = self.allocate_region_id();
        let mut right_region = self.regions.get(&owner_key).cloned().ok_or_else(|| {
            RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::RegionNotFound,
                owner_key,
                "内部分区查找失败",
            )
        })?;
        if let Some(left_region) = self.regions.get_mut(&owner_key) {
            left_region.end_measure = MeasureIndex(split_measure.0.saturating_sub(1));
        }
        right_region.id = new_id;
        right_region.name = right_name.into();
        right_region.start_measure = split_measure;
        right_region.start_number = right_start_number;
        right_region.validate()?;
        self.regions.insert(split_measure, right_region);
        Ok(new_id)
    }

    pub fn add_break(&mut self, rule_entry: MeasureNumberBreak) -> Result<(), RehearsalSpecError> {
        if let SkippedMeasureRule::SubMeasureSuffix { ref suffix } = rule_entry.rule {
            validate_label_text(suffix, false)?;
        }
        if let SkippedMeasureRule::CutJumpTo { next_number } = rule_entry.rule
            && next_number == 0
        {
            return Err(RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::InvalidBreakRule,
                rule_entry.measure,
                "删节跳号规则的目标小节号必须大于 0",
            ));
        }
        validate_label_text(&rule_entry.reason, true)?;
        self.breaks.insert(rule_entry.measure, rule_entry);
        Ok(())
    }

    pub fn remove_break(&mut self, measure: MeasureIndex) -> Option<MeasureNumberBreak> {
        self.breaks.remove(&measure)
    }

    pub fn pickup_measures(&self) -> BTreeSet<MeasureIndex> {
        self.breaks
            .iter()
            .filter(|(_, b)| matches!(b.rule, SkippedMeasureRule::PickupMeasure))
            .map(|(m, _)| *m)
            .collect()
    }

    fn format_core_number(region: &MeasureNumberRegion, number: u32) -> String {
        let base = match region.format {
            MeasureNumberFormat::Arabic => number.to_string(),
            MeasureNumberFormat::RomanUpper => {
                to_roman_numeral(number, true).unwrap_or_else(|_| number.to_string())
            }
            MeasureNumberFormat::RomanLower => {
                to_roman_numeral(number, false).unwrap_or_else(|_| number.to_string())
            }
            MeasureNumberFormat::Hidden => String::new(),
        };
        if base.is_empty() {
            String::new()
        } else {
            format!("{}{}{}", region.prefix, base, region.suffix)
        }
    }

    fn find_region(&self, measure: MeasureIndex) -> Option<&MeasureNumberRegion> {
        self.regions
            .range(..=measure)
            .next_back()
            .map(|(_, reg)| reg)
            .filter(|reg| reg.contains(measure))
    }

    pub fn resolve_all(
        &self,
        total_measures: u32,
        system_starts: &BTreeSet<MeasureIndex>,
        rehearsal_measures: &BTreeSet<MeasureIndex>,
        multi_bar_rests: &BTreeMap<MeasureIndex, u32>,
    ) -> Result<Vec<ResolvedMeasureNumber>, RehearsalSpecError> {
        if total_measures == 0 || total_measures > MAX_MEASURE_COUNT {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidMeasureCount,
                "小节总数必须位于 1 到 100000 之间",
            ));
        }
        let mut results = Vec::with_capacity(total_measures as usize);
        let mut current_region_id: Option<NumberingRegionId> = None;
        let mut counter: u32 = 1;
        let mut last_valid_display = String::new();
        let mut last_valid_number: Option<u32> = None;

        for raw in 0..total_measures {
            let measure = MeasureIndex(raw);
            let region = self.find_region(measure).ok_or_else(|| {
                RehearsalSpecError::at_measure(
                    RehearsalSpecErrorKind::RegionNotFound,
                    measure,
                    "该小节未被任何小节号分区覆盖",
                )
            })?;
            if current_region_id != Some(region.id) {
                current_region_id = Some(region.id);
                counter = region.start_number;
            }
            let break_rule = self.breaks.get(&measure).map(|b| &b.rule);
            let mut is_excluded = false;
            let mut display_text = String::new();
            let mut numeric_value: Option<u32> = None;
            let mut force_hidden = false;

            match break_rule {
                Some(SkippedMeasureRule::PickupMeasure) => {
                    is_excluded = true;
                    if region.count_pickup_as_zero {
                        numeric_value = Some(0);
                        display_text = Self::format_core_number(region, 0);
                    }
                    if !region.show_on_pickup_measure {
                        force_hidden = true;
                    }
                }
                Some(SkippedMeasureRule::ExcludedFromCount) => {
                    is_excluded = true;
                    force_hidden = true;
                }
                Some(SkippedMeasureRule::SubMeasureSuffix { suffix }) => {
                    is_excluded = true;
                    numeric_value = last_valid_number;
                    display_text = if last_valid_display.is_empty() {
                        suffix.clone()
                    } else {
                        format!("{last_valid_display}{suffix}")
                    };
                }
                Some(SkippedMeasureRule::CutJumpTo { next_number }) => {
                    counter = *next_number;
                    numeric_value = Some(counter);
                    display_text = Self::format_core_number(region, counter);
                    last_valid_display = display_text.clone();
                    last_valid_number = Some(counter);
                    counter = counter.saturating_add(1);
                }
                Some(SkippedMeasureRule::RepeatedRangeLabel { range_end_number }) => {
                    numeric_value = Some(counter);
                    let start_text = Self::format_core_number(region, counter);
                    let end_text = Self::format_core_number(region, *range_end_number);
                    display_text = format!("{start_text}({end_text})");
                    last_valid_display = start_text;
                    last_valid_number = Some(counter);
                    counter = counter.saturating_add(1);
                }
                None => {
                    numeric_value = Some(counter);
                    display_text = Self::format_core_number(region, counter);
                    last_valid_display = display_text.clone();
                    last_valid_number = Some(counter);
                    counter = counter.saturating_add(1);
                }
            }

            let is_system_start = system_starts.contains(&measure);
            let is_region_start = measure == region.start_measure;
            let rest_len = multi_bar_rests.get(&measure).copied().unwrap_or(0);
            let is_multi_bar_rest = rest_len >= 2;
            let mut is_visible = match region.visibility {
                MeasureNumberVisibility::Hidden => false,
                MeasureNumberVisibility::EveryMeasure => true,
                MeasureNumberVisibility::StartOfSystem => is_system_start,
                MeasureNumberVisibility::EveryN(step) => numeric_value
                    .map(|n| n > 0 && n % step == 0)
                    .unwrap_or(false),
                MeasureNumberVisibility::MultiBarRestOnly => is_multi_bar_rest,
            };
            if is_region_start && region.show_on_first_measure_of_region && !is_excluded {
                is_visible = true;
            }
            if is_multi_bar_rest && region.visibility != MeasureNumberVisibility::Hidden {
                is_visible = true;
            }
            if force_hidden || region.format == MeasureNumberFormat::Hidden {
                is_visible = false;
            }
            let is_suppressed_by_rehearsal = self.suppress_when_rehearsal_present
                && rehearsal_measures.contains(&measure)
                && !is_multi_bar_rest;
            if is_suppressed_by_rehearsal {
                is_visible = false;
            }
            let multi_bar_rest_span_end = if is_multi_bar_rest {
                numeric_value.map(|start| {
                    let end_num = start.saturating_add(rest_len.saturating_sub(1));
                    Self::format_core_number(region, end_num)
                })
            } else {
                None
            };

            results.push(ResolvedMeasureNumber {
                measure,
                display_text,
                numeric_value,
                is_visible,
                is_excluded,
                is_suppressed_by_rehearsal,
                region_id: region.id,
                multi_bar_rest_span_end,
                enclosure: region.enclosure,
                placement: region.placement,
            });
        }
        Ok(results)
    }

    pub fn display_map(resolved: &[ResolvedMeasureNumber]) -> BTreeMap<MeasureIndex, String> {
        resolved
            .iter()
            .filter(|r| !r.display_text.is_empty())
            .map(|r| (r.measure, r.display_text.clone()))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarlineKind {
    Single,
    Double,
    Final,
    RepeatStart,
    RepeatEnd,
    RepeatBoth,
    Dashed,
    Dotted,
    ShortTick,
    Invisible,
    Heavy,
    HeavyLight,
}

impl BarlineKind {
    pub fn precedence(self) -> u8 {
        match self {
            Self::Invisible => 0,
            Self::ShortTick => 1,
            Self::Dotted => 2,
            Self::Dashed => 3,
            Self::Single => 4,
            Self::Double => 5,
            Self::Heavy => 6,
            Self::HeavyLight => 7,
            Self::RepeatStart => 8,
            Self::RepeatEnd => 9,
            Self::RepeatBoth => 10,
            Self::Final => 11,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Single => "单纵线",
            Self::Double => "双纵线",
            Self::Final => "终止线",
            Self::RepeatStart => "前反复记号",
            Self::RepeatEnd => "后反复记号",
            Self::RepeatBoth => "双向反复记号",
            Self::Dashed => "虚线小节线",
            Self::Dotted => "点线小节线",
            Self::ShortTick => "短勾小节线",
            Self::Invisible => "隐藏小节线",
            Self::Heavy => "粗纵线",
            Self::HeavyLight => "粗细双纵线",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarlineSpanPolicy {
    IndividualStaves,
    ThroughGroup,
    FullSystem,
    Mensurstrich,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarlineAutoReason {
    KeySignatureChange,
    TimeSignatureChange,
    TempoChange,
    RehearsalMark,
    SectionBoundary,
    CodaOrSegno,
    ScoreEnd,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarlineGeometrySpec {
    pub thin_line_width_sp: f64,
    pub thick_line_width_sp: f64,
    pub double_gap_sp: f64,
    pub repeat_dot_radius_sp: f64,
    pub repeat_dot_offset_sp: f64,
    pub dash_length_sp: f64,
    pub dash_gap_sp: f64,
    pub wing_length_sp: f64,
    pub min_left_padding_sp: f64,
    pub min_right_padding_sp: f64,
}

impl Default for BarlineGeometrySpec {
    fn default() -> Self {
        Self {
            thin_line_width_sp: DEFAULT_THIN_LINE_SP,
            thick_line_width_sp: DEFAULT_THICK_LINE_SP,
            double_gap_sp: DEFAULT_DOUBLE_GAP_SP,
            repeat_dot_radius_sp: DEFAULT_REPEAT_DOT_RADIUS_SP,
            repeat_dot_offset_sp: DEFAULT_REPEAT_DOT_OFFSET_SP,
            dash_length_sp: DEFAULT_DASH_LENGTH_SP,
            dash_gap_sp: DEFAULT_DASH_GAP_SP,
            wing_length_sp: DEFAULT_WING_LENGTH_SP,
            min_left_padding_sp: DEFAULT_BARLINE_PADDING_SP,
            min_right_padding_sp: DEFAULT_BARLINE_PADDING_SP,
        }
    }
}

impl BarlineGeometrySpec {
    pub fn validate(&self) -> Result<(), RehearsalSpecError> {
        let fields = [
            self.thin_line_width_sp,
            self.thick_line_width_sp,
            self.double_gap_sp,
            self.repeat_dot_radius_sp,
            self.repeat_dot_offset_sp,
            self.dash_length_sp,
            self.dash_gap_sp,
            self.wing_length_sp,
            self.min_left_padding_sp,
            self.min_right_padding_sp,
        ];
        if fields.iter().any(|v| !v.is_finite() || *v < 0.0) {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidParameter,
                "纵线几何尺寸必须为非负有限数值",
            ));
        }
        if self.thin_line_width_sp <= 0.0 || self.thick_line_width_sp <= 0.0 {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidParameter,
                "细纵线与粗纵线宽度必须大于 0",
            ));
        }
        if self.thick_line_width_sp < self.thin_line_width_sp {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidParameter,
                "粗纵线宽度不能小于细纵线宽度",
            ));
        }
        Ok(())
    }

    pub fn barline_width_sp(&self, kind: BarlineKind) -> f64 {
        let dot_w = self.repeat_dot_offset_sp + self.repeat_dot_radius_sp * 2.0;
        match kind {
            BarlineKind::Invisible => 0.0,
            BarlineKind::Single
            | BarlineKind::Dashed
            | BarlineKind::Dotted
            | BarlineKind::ShortTick => self.thin_line_width_sp,
            BarlineKind::Heavy => self.thick_line_width_sp,
            BarlineKind::Double => self.thin_line_width_sp * 2.0 + self.double_gap_sp,
            BarlineKind::Final | BarlineKind::HeavyLight => {
                self.thin_line_width_sp + self.double_gap_sp + self.thick_line_width_sp
            }
            BarlineKind::RepeatStart | BarlineKind::RepeatEnd => {
                self.thin_line_width_sp + self.double_gap_sp + self.thick_line_width_sp + dot_w
            }
            BarlineKind::RepeatBoth => {
                self.thin_line_width_sp * 2.0
                    + self.double_gap_sp * 2.0
                    + self.thick_line_width_sp
                    + dot_w * 2.0
            }
        }
    }

    pub fn total_clearance_sp(&self, kind: BarlineKind) -> f64 {
        if kind == BarlineKind::Invisible {
            0.0
        } else {
            self.min_left_padding_sp + self.barline_width_sp(kind) + self.min_right_padding_sp
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarlineEntry {
    pub id: BarlineId,
    pub after_measure: MeasureIndex,
    pub kind: BarlineKind,
    pub span_policy: BarlineSpanPolicy,
    pub auto_reasons: BTreeSet<BarlineAutoReason>,
    pub is_manual_override: bool,
    pub staff_groups: BTreeSet<StaffGroupId>,
    pub allow_system_break_after: bool,
    pub width_sp: f64,
    pub clearance_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarlineSplitInstruction {
    pub after_measure: MeasureIndex,
    pub end_of_prev_system: BarlineKind,
    pub start_of_next_system: Option<BarlineKind>,
    pub needs_cautionary_header: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarlineRuleConfig {
    pub default_span: BarlineSpanPolicy,
    pub geometry: BarlineGeometrySpec,
    pub auto_double_before_key_change: bool,
    pub auto_double_before_time_change: bool,
    pub auto_double_at_rehearsal_mark: bool,
    pub auto_final_at_score_end: bool,
    pub split_repeat_both_at_system_break: bool,
    pub split_repeat_start_at_system_break: bool,
}

impl Default for BarlineRuleConfig {
    fn default() -> Self {
        Self {
            default_span: BarlineSpanPolicy::ThroughGroup,
            geometry: BarlineGeometrySpec::default(),
            auto_double_before_key_change: true,
            auto_double_before_time_change: true,
            auto_double_at_rehearsal_mark: true,
            auto_final_at_score_end: true,
            split_repeat_both_at_system_break: true,
            split_repeat_start_at_system_break: true,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScoreBoundaryEvents {
    pub key_change_measures: BTreeSet<MeasureIndex>,
    pub time_change_measures: BTreeSet<MeasureIndex>,
    pub tempo_change_measures: BTreeSet<MeasureIndex>,
    pub section_start_measures: BTreeSet<MeasureIndex>,
    pub coda_segno_measures: BTreeSet<MeasureIndex>,
}

#[derive(Debug, Clone)]
pub struct BarlineLayoutEngine {
    config: BarlineRuleConfig,
    manual_barlines:
        BTreeMap<MeasureIndex, (BarlineKind, BarlineSpanPolicy, BTreeSet<StaffGroupId>)>,
    next_id: u64,
}

impl BarlineLayoutEngine {
    pub fn new(config: BarlineRuleConfig) -> Result<Self, RehearsalSpecError> {
        config.geometry.validate()?;
        Ok(Self {
            config,
            manual_barlines: BTreeMap::new(),
            next_id: 1,
        })
    }

    pub fn config(&self) -> &BarlineRuleConfig {
        &self.config
    }

    pub fn set_manual_barline(
        &mut self,
        after_measure: MeasureIndex,
        kind: BarlineKind,
        span_policy: BarlineSpanPolicy,
        staff_groups: BTreeSet<StaffGroupId>,
    ) -> Result<(), RehearsalSpecError> {
        if span_policy == BarlineSpanPolicy::ThroughGroup && staff_groups.is_empty() {
            return Err(RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::InvalidBarlineSpan,
                after_measure,
                "贯通谱表族模式必须至少指定一个谱表族标识",
            ));
        }
        self.manual_barlines
            .insert(after_measure, (kind, span_policy, staff_groups));
        Ok(())
    }

    pub fn remove_manual_barline(&mut self, after_measure: MeasureIndex) -> bool {
        self.manual_barlines.remove(&after_measure).is_some()
    }

    pub fn resolve_barlines(
        &mut self,
        total_measures: u32,
        rehearsal_measures: &BTreeSet<MeasureIndex>,
        events: &ScoreBoundaryEvents,
        system_end_measures: &BTreeSet<MeasureIndex>,
    ) -> Result<(Vec<BarlineEntry>, Vec<BarlineSplitInstruction>), RehearsalSpecError> {
        if total_measures == 0 || total_measures > MAX_MEASURE_COUNT {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidMeasureCount,
                "小节总数必须位于 1 到 100000 之间",
            ));
        }
        let mut entries = Vec::with_capacity(total_measures as usize);
        let mut splits = Vec::new();
        let last_measure = MeasureIndex(total_measures.saturating_sub(1));

        for raw in 0..total_measures {
            let measure = MeasureIndex(raw);
            let next_measure = MeasureIndex(raw.saturating_add(1));
            let mut auto_reasons = BTreeSet::new();
            let mut auto_kind = BarlineKind::Single;

            if raw + 1 < total_measures {
                if self.config.auto_double_before_key_change
                    && events.key_change_measures.contains(&next_measure)
                {
                    auto_reasons.insert(BarlineAutoReason::KeySignatureChange);
                    auto_kind = BarlineKind::Double;
                }
                if self.config.auto_double_before_time_change
                    && events.time_change_measures.contains(&next_measure)
                {
                    auto_reasons.insert(BarlineAutoReason::TimeSignatureChange);
                    auto_kind = BarlineKind::Double;
                }
                if self.config.auto_double_at_rehearsal_mark
                    && rehearsal_measures.contains(&next_measure)
                {
                    auto_reasons.insert(BarlineAutoReason::RehearsalMark);
                    auto_kind = BarlineKind::Double;
                }
                if events.section_start_measures.contains(&next_measure) {
                    auto_reasons.insert(BarlineAutoReason::SectionBoundary);
                    auto_kind = BarlineKind::Double;
                }
                if events.coda_segno_measures.contains(&next_measure) {
                    auto_reasons.insert(BarlineAutoReason::CodaOrSegno);
                    auto_kind = BarlineKind::Double;
                }
                if events.tempo_change_measures.contains(&next_measure) {
                    auto_reasons.insert(BarlineAutoReason::TempoChange);
                }
            } else if self.config.auto_final_at_score_end {
                auto_reasons.insert(BarlineAutoReason::ScoreEnd);
                auto_kind = BarlineKind::Final;
            }

            let (kind, span_policy, staff_groups, is_manual_override) =
                if let Some((m_kind, m_span, m_groups)) = self.manual_barlines.get(&measure) {
                    let chosen = if m_kind.precedence() >= auto_kind.precedence()
                        || matches!(
                            m_kind,
                            BarlineKind::Invisible
                                | BarlineKind::Dashed
                                | BarlineKind::Dotted
                                | BarlineKind::ShortTick
                        ) {
                        *m_kind
                    } else {
                        auto_kind
                    };
                    (chosen, *m_span, m_groups.clone(), true)
                } else {
                    (auto_kind, self.config.default_span, BTreeSet::new(), false)
                };

            let id = BarlineId(self.next_id);
            self.next_id = self.next_id.saturating_add(1);
            let is_system_end = system_end_measures.contains(&measure) && measure != last_measure;
            let needs_cautionary = events.key_change_measures.contains(&next_measure)
                || events.time_change_measures.contains(&next_measure);

            if is_system_end {
                let split = match kind {
                    BarlineKind::RepeatBoth if self.config.split_repeat_both_at_system_break => {
                        Some(BarlineSplitInstruction {
                            after_measure: measure,
                            end_of_prev_system: BarlineKind::RepeatEnd,
                            start_of_next_system: Some(BarlineKind::RepeatStart),
                            needs_cautionary_header: needs_cautionary,
                        })
                    }
                    BarlineKind::RepeatStart if self.config.split_repeat_start_at_system_break => {
                        Some(BarlineSplitInstruction {
                            after_measure: measure,
                            end_of_prev_system: BarlineKind::Single,
                            start_of_next_system: Some(BarlineKind::RepeatStart),
                            needs_cautionary_header: needs_cautionary,
                        })
                    }
                    BarlineKind::Double if needs_cautionary => Some(BarlineSplitInstruction {
                        after_measure: measure,
                        end_of_prev_system: BarlineKind::Double,
                        start_of_next_system: None,
                        needs_cautionary_header: true,
                    }),
                    _ => None,
                };
                if let Some(inst) = split {
                    splits.push(inst);
                }
            }

            let width_sp = self.config.geometry.barline_width_sp(kind);
            let clearance_sp = self.config.geometry.total_clearance_sp(kind);
            entries.push(BarlineEntry {
                id,
                after_measure: measure,
                kind,
                span_policy,
                auto_reasons,
                is_manual_override,
                staff_groups,
                allow_system_break_after: !matches!(kind, BarlineKind::Invisible),
                width_sp,
                clearance_sp,
            });
        }

        Ok((entries, splits))
    }

    pub fn audit_repeats(barlines: &[BarlineEntry], report: &mut RehearsalAuditReport) {
        let mut open_repeats = 0i32;
        for entry in barlines {
            match entry.kind {
                BarlineKind::RepeatStart => {
                    if open_repeats > 0 {
                        report.push(
                            AuditSeverity::Warning,
                            "REPEAT_NESTED_START",
                            Some(entry.after_measure),
                            "检测到嵌套前反复记号，请确认是否存在未闭合的反复段落",
                        );
                    }
                    open_repeats += 1;
                }
                BarlineKind::RepeatEnd => {
                    if open_repeats > 0 {
                        open_repeats -= 1;
                    } else {
                        report.push(
                            AuditSeverity::Info,
                            "REPEAT_IMPLICIT_START",
                            Some(entry.after_measure),
                            "后反复记号无显式前反复记号，将默认反复回乐曲起始处",
                        );
                    }
                }
                BarlineKind::RepeatBoth => {
                    if open_repeats == 0 {
                        report.push(
                            AuditSeverity::Info,
                            "REPEAT_BOTH_IMPLICIT_OPEN",
                            Some(entry.after_measure),
                            "双向反复记号前半段无显式前反复记号，将默认反复回乐曲起始处",
                        );
                    }
                    open_repeats = 1;
                }
                _ => {}
            }
        }
        if open_repeats > 0 {
            let last_measure = barlines.last().map(|b| b.after_measure);
            report.push(
                AuditSeverity::Error,
                "REPEAT_UNCLOSED_START",
                last_measure,
                "存在未闭合的前反复记号，缺乏对应的后反复或双向反复记号",
            );
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemLayoutSpan {
    pub system_id: SystemId,
    pub start_measure: MeasureIndex,
    pub end_measure: MeasureIndex,
    pub measure_x_offsets_sp: BTreeMap<MeasureIndex, f64>,
    pub base_top_y_sp: f64,
    pub width_sp: f64,
}

impl SystemLayoutSpan {
    pub fn validate(&self) -> Result<(), RehearsalSpecError> {
        if self.start_measure.0 > self.end_measure.0 {
            return Err(RehearsalSpecError::at_measure(
                RehearsalSpecErrorKind::InvalidSystemSpan,
                self.start_measure,
                "系统行起始小节不能大于结束小节",
            ));
        }
        if !self.width_sp.is_finite() || self.width_sp <= 0.0 {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidSystemSpan,
                "系统行宽度必须为正有限值",
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngravedLabelKind {
    RehearsalMark,
    MeasureNumber,
    MultiBarRestRange,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngravedLabelBox {
    pub kind: EngravedLabelKind,
    pub system_id: SystemId,
    pub measure: MeasureIndex,
    pub text: String,
    pub x_sp: f64,
    pub y_sp: f64,
    pub width_sp: f64,
    pub height_sp: f64,
    pub lift_iterations: u8,
}

impl EngravedLabelBox {
    pub fn right_sp(&self) -> f64 {
        self.x_sp + self.width_sp
    }

    pub fn bottom_sp(&self) -> f64 {
        self.y_sp + self.height_sp
    }

    pub fn intersects_with_gap(&self, other: &Self, gap_sp: f64) -> bool {
        if self.system_id != other.system_id {
            return false;
        }
        let x_overlap =
            self.x_sp < other.right_sp() + gap_sp && other.x_sp < self.right_sp() + gap_sp;
        let y_overlap =
            self.y_sp < other.bottom_sp() + gap_sp && other.y_sp < self.bottom_sp() + gap_sp;
        x_overlap && y_overlap
    }
}

pub fn resolve_label_collisions(
    boxes: &mut [EngravedLabelBox],
    min_gap_sp: f64,
    lift_step_sp: f64,
    report: &mut RehearsalAuditReport,
) -> usize {
    let mut lifts_applied = 0usize;
    let len = boxes.len();
    for i in 0..len {
        let mut iter = 0usize;
        while iter < MAX_COLLISION_ITERATIONS {
            let mut collided = false;
            for j in 0..i {
                if boxes[i].intersects_with_gap(&boxes[j], min_gap_sp) {
                    collided = true;
                    break;
                }
            }
            if !collided {
                break;
            }
            boxes[i].y_sp -= lift_step_sp;
            boxes[i].lift_iterations = boxes[i].lift_iterations.saturating_add(1);
            lifts_applied = lifts_applied.saturating_add(1);
            iter += 1;
        }
        if iter == MAX_COLLISION_ITERATIONS {
            report.push(
                AuditSeverity::Warning,
                "LABEL_COLLISION_UNRESOLVED",
                Some(boxes[i].measure),
                format!("标签 {} 在最大避让轮次后仍可能存在轻微重叠", boxes[i].text),
            );
        }
    }
    lifts_applied
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreBarlineMarkPlan {
    pub total_measures: u32,
    pub rehearsal_marks: Vec<RehearsalMarkSpec>,
    pub measure_numbers: Vec<ResolvedMeasureNumber>,
    pub barlines: Vec<BarlineEntry>,
    pub system_splits: Vec<BarlineSplitInstruction>,
    pub label_boxes: Vec<EngravedLabelBox>,
    pub collision_lifts: usize,
    pub audit_report: RehearsalAuditReport,
    pub checksum: u64,
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

impl ScoreBarlineMarkPlan {
    pub fn export_snapshot_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "SCORE_W93_V1 total_measures={}",
            self.total_measures
        ));
        for mark in &self.rehearsal_marks {
            lines.push(format!(
                "REH m={} label={} manual={}",
                mark.measure.0, mark.resolved_label, mark.is_manual_override
            ));
        }
        for num in &self.measure_numbers {
            if num.is_visible || num.is_excluded || num.is_suppressed_by_rehearsal {
                lines.push(format!(
                    "MNUM m={} text={} vis={} excl={} sup={}",
                    num.measure.0,
                    num.display_text,
                    num.is_visible,
                    num.is_excluded,
                    num.is_suppressed_by_rehearsal
                ));
            }
        }
        for bar in &self.barlines {
            if bar.kind != BarlineKind::Single || bar.is_manual_override {
                lines.push(format!(
                    "BAR m={} kind={} w={:.3}",
                    bar.after_measure.0,
                    bar.kind.label_zh(),
                    bar.width_sp
                ));
            }
        }
        for split in &self.system_splits {
            lines.push(format!(
                "SPLIT m={} end={} start={:?} caut={}",
                split.after_measure.0,
                split.end_of_prev_system.label_zh(),
                split.start_of_next_system.map(|k| k.label_zh()),
                split.needs_cautionary_header
            ));
        }
        lines.join("\n")
    }

    pub fn verify_checksum(&self) -> Result<(), RehearsalSpecError> {
        let text = self.export_snapshot_text();
        let computed = fnv1a_64(text.as_bytes());
        if computed != self.checksum {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::ChecksumMismatch,
                format!(
                    "快照校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                    self.checksum, computed
                ),
            ));
        }
        Ok(())
    }

    pub fn total_barline_clearance_sp(&self) -> f64 {
        self.barlines.iter().map(|b| b.clearance_sp).sum()
    }
}

pub struct ScoreTypographyCoordinator;

impl ScoreTypographyCoordinator {
    pub fn build_plan(
        total_measures: u32,
        rehearsal_engine: &mut RehearsalSequenceEngine,
        numbering: &MeasureNumberResolver,
        barline_engine: &mut BarlineLayoutEngine,
        systems: &[SystemLayoutSpan],
        boundary_events: &ScoreBoundaryEvents,
        multi_bar_rests: &BTreeMap<MeasureIndex, u32>,
    ) -> Result<ScoreBarlineMarkPlan, RehearsalSpecError> {
        if total_measures == 0 || total_measures > MAX_MEASURE_COUNT {
            return Err(RehearsalSpecError::new(
                RehearsalSpecErrorKind::InvalidMeasureCount,
                "小节总数必须位于 1 到 100000 之间",
            ));
        }
        let mut system_starts = BTreeSet::new();
        let mut system_ends = BTreeSet::new();
        let mut measure_to_system: BTreeMap<MeasureIndex, &SystemLayoutSpan> = BTreeMap::new();
        for sys in systems {
            sys.validate()?;
            system_starts.insert(sys.start_measure);
            system_ends.insert(sys.end_measure);
            for raw in sys.start_measure.0..=sys.end_measure.0 {
                measure_to_system.insert(MeasureIndex(raw), sys);
            }
        }

        let rehearsal_anchors = rehearsal_engine.anchor_set();
        let measure_numbers = numbering.resolve_all(
            total_measures,
            &system_starts,
            &rehearsal_anchors,
            multi_bar_rests,
        )?;
        let display_map = MeasureNumberResolver::display_map(&measure_numbers);
        if rehearsal_engine.config().auto_resequence {
            rehearsal_engine.resequence(&display_map);
        }
        let rehearsal_marks: Vec<RehearsalMarkSpec> =
            rehearsal_engine.marks().values().cloned().collect();

        let (barlines, system_splits) = barline_engine.resolve_barlines(
            total_measures,
            &rehearsal_anchors,
            boundary_events,
            &system_ends,
        )?;

        let mut audit_report = RehearsalAuditReport::default();
        let pickup_set = numbering.pickup_measures();
        rehearsal_engine.audit(&pickup_set, &mut audit_report);
        BarlineLayoutEngine::audit_repeats(&barlines, &mut audit_report);

        let mut label_boxes = Vec::new();
        let reh_padding = rehearsal_engine.config().default_padding_sp;
        for mark in &rehearsal_marks {
            if let Some(sys) = measure_to_system.get(&mark.measure) {
                let x_sp = sys
                    .measure_x_offsets_sp
                    .get(&mark.measure)
                    .copied()
                    .unwrap_or(0.0);
                let h_sp = mark.estimated_height_sp(reh_padding);
                let y_sp = sys.base_top_y_sp - h_sp - 0.8 + mark.vertical_offset_sp;
                label_boxes.push(EngravedLabelBox {
                    kind: EngravedLabelKind::RehearsalMark,
                    system_id: sys.system_id,
                    measure: mark.measure,
                    text: mark.resolved_label.clone(),
                    x_sp,
                    y_sp,
                    width_sp: mark.estimated_width_sp(reh_padding),
                    height_sp: h_sp,
                    lift_iterations: 0,
                });
            }
        }
        for num in &measure_numbers {
            if !num.is_visible {
                continue;
            }
            if let Some(sys) = measure_to_system.get(&num.measure) {
                let text = match &num.multi_bar_rest_span_end {
                    Some(end_txt) => format!("{}-{}", num.display_text, end_txt),
                    None => num.display_text.clone(),
                };
                let kind = if num.multi_bar_rest_span_end.is_some() {
                    EngravedLabelKind::MultiBarRestRange
                } else {
                    EngravedLabelKind::MeasureNumber
                };
                let x_sp = sys
                    .measure_x_offsets_sp
                    .get(&num.measure)
                    .copied()
                    .unwrap_or(0.0);
                let h_sp =
                    DEFAULT_MEASURE_NUM_FONT_PT / PT_PER_SP + num.enclosure.extra_height_sp();
                let w_sp = text.chars().count().max(1) as f64
                    * (DEFAULT_MEASURE_NUM_FONT_PT / PT_PER_SP)
                    * DEFAULT_CHAR_WIDTH_RATIO
                    + num.enclosure.extra_width_sp();
                let y_sp = sys.base_top_y_sp - h_sp - 0.5;
                label_boxes.push(EngravedLabelBox {
                    kind,
                    system_id: sys.system_id,
                    measure: num.measure,
                    text,
                    x_sp,
                    y_sp,
                    width_sp: w_sp,
                    height_sp: h_sp,
                    lift_iterations: 0,
                });
            }
        }

        let collision_lifts = resolve_label_collisions(
            &mut label_boxes,
            DEFAULT_MIN_COLLISION_GAP_SP,
            DEFAULT_VERTICAL_LIFT_STEP_SP,
            &mut audit_report,
        );

        let mut plan = ScoreBarlineMarkPlan {
            total_measures,
            rehearsal_marks,
            measure_numbers,
            barlines,
            system_splits,
            label_boxes,
            collision_lifts,
            audit_report,
            checksum: 0,
        };
        let snapshot = plan.export_snapshot_text();
        plan.checksum = fnv1a_64(snapshot.as_bytes());
        Ok(plan)
    }
}

#[cfg(test)]
mod tests;
