use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaKind {
    OctaveUp,
    OctaveDown,
    TwoOctavesUp,
    TwoOctavesDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaDirection {
    Up,
    Down,
}

impl OttavaKind {
    pub fn code(&self) -> &'static str {
        match self {
            Self::OctaveUp => "8va",
            Self::OctaveDown => "8vb",
            Self::TwoOctavesUp => "15ma",
            Self::TwoOctavesDown => "15mb",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "8va" | "8a" | "ottava_alta" => Some(Self::OctaveUp),
            "8vb" | "8b" | "ottava_bassa" => Some(Self::OctaveDown),
            "15ma" | "15a" | "quindicesima_alta" => Some(Self::TwoOctavesUp),
            "15mb" | "15b" | "quindicesima_bassa" => Some(Self::TwoOctavesDown),
            _ => None,
        }
    }

    pub fn semitone_offset(&self) -> i8 {
        match self {
            Self::OctaveUp => 12,
            Self::OctaveDown => -12,
            Self::TwoOctavesUp => 24,
            Self::TwoOctavesDown => -24,
        }
    }

    pub fn diatonic_step_offset(&self) -> i8 {
        match self {
            Self::OctaveUp => 7,
            Self::OctaveDown => -7,
            Self::TwoOctavesUp => 14,
            Self::TwoOctavesDown => -14,
        }
    }

    pub fn octave_offset(&self) -> i8 {
        match self {
            Self::OctaveUp => 1,
            Self::OctaveDown => -1,
            Self::TwoOctavesUp => 2,
            Self::TwoOctavesDown => -2,
        }
    }

    pub fn direction(&self) -> OttavaDirection {
        match self {
            Self::OctaveUp | Self::TwoOctavesUp => OttavaDirection::Up,
            Self::OctaveDown | Self::TwoOctavesDown => OttavaDirection::Down,
        }
    }

    pub fn is_upward(&self) -> bool {
        matches!(self.direction(), OttavaDirection::Up)
    }

    pub fn is_downward(&self) -> bool {
        matches!(self.direction(), OttavaDirection::Down)
    }

    pub fn all() -> [Self; 4] {
        [
            Self::OctaveUp,
            Self::OctaveDown,
            Self::TwoOctavesUp,
            Self::TwoOctavesDown,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LocoMode {
    ImplicitEnd,
    ExplicitLoco,
    SystemBreakCarry,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaPolicy {
    pub max_span_ticks: u64,
    pub min_span_ticks: u64,
    pub allow_overlapping_same_staff: bool,
    pub allow_nested_different_kind: bool,
    pub allow_cross_staff_span: bool,
    pub require_explicit_loco_after_ticks: Option<u64>,
    pub midi_min: u8,
    pub midi_max: u8,
    pub strict_diatonic_bounds: bool,
}

impl Default for OttavaPolicy {
    fn default() -> Self {
        Self {
            max_span_ticks: 15_360,
            min_span_ticks: 120,
            allow_overlapping_same_staff: false,
            allow_nested_different_kind: false,
            allow_cross_staff_span: false,
            require_explicit_loco_after_ticks: Some(3_840),
            midi_min: 0,
            midi_max: 127,
            strict_diatonic_bounds: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaSpan {
    pub span_id: String,
    pub staff_id: String,
    pub end_staff_id: Option<String>,
    pub voice_id: Option<String>,
    pub kind: OttavaKind,
    pub start_tick: u64,
    pub end_tick: u64,
    pub loco_mode: LocoMode,
    pub has_end_hook: bool,
    pub explicit_loco_tick: Option<u64>,
    pub label_override: Option<String>,
    pub system_break_ticks: Vec<u64>,
}

impl OttavaSpan {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        if self.end_tick <= self.start_tick || other.end_tick <= other.start_tick {
            return false;
        }
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }

    pub fn effective_end_staff(&self) -> &str {
        self.end_staff_id
            .as_deref()
            .unwrap_or(self.staff_id.as_str())
    }

    pub fn is_cross_staff(&self) -> bool {
        self.effective_end_staff() != self.staff_id.as_str()
    }

    pub fn matches_voice(&self, voice_id: Option<&str>) -> bool {
        match (self.voice_id.as_deref(), voice_id) {
            (None, _) => true,
            (Some(span_voice), Some(note_voice)) => span_voice == note_voice,
            (Some(_), None) => false,
        }
    }

    pub fn is_nested_inside(&self, outer: &Self) -> bool {
        self.start_tick >= outer.start_tick
            && self.end_tick <= outer.end_tick
            && (self.start_tick > outer.start_tick || self.end_tick < outer.end_tick)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DiatonicPitch {
    pub step: u8,
    pub alter: i8,
    pub octave: i8,
}

impl DiatonicPitch {
    pub fn new(step: u8, alter: i8, octave: i8) -> Result<Self, String> {
        if step > 6 {
            return Err("自然音级索引必须在 0 到 6 之间".to_string());
        }
        if !(-2..=2).contains(&alter) {
            return Err("变音记号偏移必须在 -2 到 2 之间".to_string());
        }
        if !(-1..=9).contains(&octave) {
            return Err("八度编号必须在 -1 到 9 之间".to_string());
        }
        Ok(Self {
            step,
            alter,
            octave,
        })
    }

    pub fn to_diatonic_index(&self) -> i32 {
        i32::from(self.octave) * 7 + i32::from(self.step)
    }

    pub fn to_midi(&self) -> Result<u8, String> {
        if self.step > 6 {
            return Err("自然音级索引必须在 0 到 6 之间".to_string());
        }
        let base_semitone = match self.step {
            0 => 0,
            1 => 2,
            2 => 4,
            3 => 5,
            4 => 7,
            5 => 9,
            _ => 11,
        };
        let midi = (i32::from(self.octave) + 1) * 12 + base_semitone + i32::from(self.alter);
        if !(0..=127).contains(&midi) {
            return Err("自然音高换算后的 MIDI 编号超出 0 到 127 范围".to_string());
        }
        Ok(midi as u8)
    }

    pub fn shift_by_ottava(&self, kind: OttavaKind) -> Result<Self, String> {
        let shifted_octave = i16::from(self.octave) + i16::from(kind.octave_offset());
        if !(-1..=9).contains(&shifted_octave) {
            return Err("八度移位后的自然音高八度超出 -1 到 9 范围".to_string());
        }
        Self::new(self.step, self.alter, shifted_octave as i8)
    }

    pub fn written_from_sounding(&self, kind: OttavaKind) -> Result<Self, String> {
        let written_octave = i16::from(self.octave) - i16::from(kind.octave_offset());
        if !(-1..=9).contains(&written_octave) {
            return Err("反算谱面音高后的八度超出 -1 到 9 范围".to_string());
        }
        Self::new(self.step, self.alter, written_octave as i8)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaNoteEvent {
    pub note_id: String,
    pub staff_id: String,
    pub voice_id: Option<String>,
    pub tick: u64,
    pub written_midi: u8,
    pub expected_sounding_midi: Option<u8>,
    pub diatonic_pitch: Option<DiatonicPitch>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvertedNotePitch {
    pub note_id: String,
    pub staff_id: String,
    pub tick: u64,
    pub written_midi: u8,
    pub sounding_midi: u8,
    pub applied_span_id: Option<String>,
    pub applied_kind: Option<OttavaKind>,
    pub semitone_offset: i8,
    pub diatonic_written: Option<DiatonicPitch>,
    pub diatonic_sounding: Option<DiatonicPitch>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaIssueCode {
    EmptySpanId,
    DuplicateSpanId,
    EmptyStaffId,
    InvalidTickOrder,
    SpanTooShort,
    SpanTooLong,
    OverlappingSpan,
    NestedSpanNotAllowed,
    CrossStaffSpanNotAllowed,
    MissingExplicitLoco,
    LocoTickOutOfRange,
    InvalidSystemBreakTick,
    WrittenPitchOutOfRange,
    SoundingPitchOutOfRange,
    SoundingPitchMismatch,
    AmbiguousActiveSpan,
    InvalidDiatonicPitch,
    MissingEndHook,
    RedundantLocoMarking,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaValidationIssue {
    pub severity: OttavaSeverity,
    pub code: OttavaIssueCode,
    pub span_id: Option<String>,
    pub note_id: Option<String>,
    pub tick: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaStaffSummary {
    pub staff_id: String,
    pub span_count: usize,
    pub note_count: usize,
    pub shifted_note_count: usize,
    pub counts_by_kind: BTreeMap<String, usize>,
    pub total_span_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaValidationReport {
    pub valid: bool,
    pub issues: Vec<OttavaValidationIssue>,
    pub error_count: usize,
    pub warning_count: usize,
    pub converted_notes: Vec<ConvertedNotePitch>,
    pub staff_summaries: BTreeMap<String, OttavaStaffSummary>,
    pub active_span_ids_by_tick: BTreeMap<u64, Vec<String>>,
    pub loco_ticks: BTreeSet<u64>,
}

pub fn written_to_sounding_midi(
    written_midi: u8,
    kind: OttavaKind,
    midi_min: u8,
    midi_max: u8,
) -> Result<u8, String> {
    if written_midi < midi_min || written_midi > midi_max {
        return Err("谱面 MIDI 音高超出允许范围".to_string());
    }
    let shifted = i16::from(written_midi) + i16::from(kind.semitone_offset());
    if shifted < i16::from(midi_min) || shifted > i16::from(midi_max) {
        return Err("八度移位后的实际 MIDI 音高超出允许范围".to_string());
    }
    Ok(shifted as u8)
}

pub fn sounding_to_written_midi(
    sounding_midi: u8,
    kind: OttavaKind,
    midi_min: u8,
    midi_max: u8,
) -> Result<u8, String> {
    if sounding_midi < midi_min || sounding_midi > midi_max {
        return Err("实际 MIDI 音高超出允许范围".to_string());
    }
    let written = i16::from(sounding_midi) - i16::from(kind.semitone_offset());
    if written < i16::from(midi_min) || written > i16::from(midi_max) {
        return Err("反算后的谱面 MIDI 音高超出允许范围".to_string());
    }
    Ok(written as u8)
}

pub fn apply_ottava_to_midi(
    written_midi: u8,
    kind: Option<OttavaKind>,
    midi_min: u8,
    midi_max: u8,
) -> Result<u8, String> {
    match kind {
        Some(active_kind) => {
            written_to_sounding_midi(written_midi, active_kind, midi_min, midi_max)
        }
        None => {
            if written_midi < midi_min || written_midi > midi_max {
                return Err("谱面 MIDI 音高超出允许范围".to_string());
            }
            Ok(written_midi)
        }
    }
}

pub fn invert_ottava_from_midi(
    sounding_midi: u8,
    kind: Option<OttavaKind>,
    midi_min: u8,
    midi_max: u8,
) -> Result<u8, String> {
    match kind {
        Some(active_kind) => {
            sounding_to_written_midi(sounding_midi, active_kind, midi_min, midi_max)
        }
        None => {
            if sounding_midi < midi_min || sounding_midi > midi_max {
                return Err("实际 MIDI 音高超出允许范围".to_string());
            }
            Ok(sounding_midi)
        }
    }
}

pub fn compute_loco_return_ticks(spans: &[OttavaSpan]) -> BTreeSet<u64> {
    let mut ticks = BTreeSet::new();
    for span in spans {
        if span.end_tick > span.start_tick {
            let return_tick = span.explicit_loco_tick.unwrap_or(span.end_tick);
            ticks.insert(return_tick);
        }
    }
    ticks
}

pub fn find_active_span_for_note<'a>(
    spans: &'a [OttavaSpan],
    staff_id: &str,
    voice_id: Option<&str>,
    tick: u64,
) -> Result<Option<&'a OttavaSpan>, String> {
    let mut matched: Vec<&'a OttavaSpan> = Vec::new();
    for span in spans {
        if span.staff_id == staff_id && span.matches_voice(voice_id) && span.contains_tick(tick) {
            matched.push(span);
        }
    }
    if matched.is_empty() {
        return Ok(None);
    }
    if matched.len() == 1 {
        return Ok(Some(matched[0]));
    }
    let voice_specific: Vec<&'a OttavaSpan> = matched
        .iter()
        .copied()
        .filter(|span| span.voice_id.is_some())
        .collect();
    if voice_specific.len() == 1 {
        return Ok(Some(voice_specific[0]));
    }
    Err("同一时刻存在多个冲突的八度记号跨度，无法确定生效记号".to_string())
}

fn push_issue(
    issues: &mut Vec<OttavaValidationIssue>,
    severity: OttavaSeverity,
    code: OttavaIssueCode,
    span_id: Option<&str>,
    note_id: Option<&str>,
    tick: Option<u64>,
    message: &str,
) {
    issues.push(OttavaValidationIssue {
        severity,
        code,
        span_id: span_id.map(str::to_string),
        note_id: note_id.map(str::to_string),
        tick,
        message: message.to_string(),
    });
}

fn validate_single_span(
    span: &OttavaSpan,
    policy: &OttavaPolicy,
    seen_ids: &mut BTreeSet<String>,
    issues: &mut Vec<OttavaValidationIssue>,
) {
    if span.span_id.trim().is_empty() {
        push_issue(
            issues,
            OttavaSeverity::Error,
            OttavaIssueCode::EmptySpanId,
            None,
            None,
            Some(span.start_tick),
            "八度记号跨度编号不能为空",
        );
    } else if !seen_ids.insert(span.span_id.clone()) {
        push_issue(
            issues,
            OttavaSeverity::Error,
            OttavaIssueCode::DuplicateSpanId,
            Some(&span.span_id),
            None,
            Some(span.start_tick),
            "八度记号跨度编号重复",
        );
    }

    if span.staff_id.trim().is_empty() {
        push_issue(
            issues,
            OttavaSeverity::Error,
            OttavaIssueCode::EmptyStaffId,
            Some(&span.span_id),
            None,
            Some(span.start_tick),
            "八度记号所属谱表编号不能为空",
        );
    }

    if span.end_tick <= span.start_tick {
        push_issue(
            issues,
            OttavaSeverity::Error,
            OttavaIssueCode::InvalidTickOrder,
            Some(&span.span_id),
            None,
            Some(span.start_tick),
            "八度记号结束位置必须晚于起始位置",
        );
        return;
    }

    let duration = span.duration_ticks();
    if duration < policy.min_span_ticks {
        push_issue(
            issues,
            OttavaSeverity::Warning,
            OttavaIssueCode::SpanTooShort,
            Some(&span.span_id),
            None,
            Some(span.start_tick),
            "八度记号持续时值低于最小建议阈值",
        );
    }

    if duration > policy.max_span_ticks {
        push_issue(
            issues,
            OttavaSeverity::Warning,
            OttavaIssueCode::SpanTooLong,
            Some(&span.span_id),
            None,
            Some(span.end_tick),
            "八度记号持续时值超过最大建议阈值，建议拆分或改为谱号替换",
        );
    }

    if span.is_cross_staff() && !policy.allow_cross_staff_span {
        push_issue(
            issues,
            OttavaSeverity::Error,
            OttavaIssueCode::CrossStaffSpanNotAllowed,
            Some(&span.span_id),
            None,
            Some(span.start_tick),
            "当前策略禁止跨谱表八度记号跨度",
        );
    }

    if let Some(threshold) = policy.require_explicit_loco_after_ticks
        && duration >= threshold
        && span.loco_mode != LocoMode::ExplicitLoco
    {
        push_issue(
            issues,
            OttavaSeverity::Warning,
            OttavaIssueCode::MissingExplicitLoco,
            Some(&span.span_id),
            None,
            Some(span.end_tick),
            "较长八度记号跨度结束处建议标注显式 loco 回位记号",
        );
    }

    if let Some(loco_tick) = span.explicit_loco_tick {
        if loco_tick < span.end_tick {
            push_issue(
                issues,
                OttavaSeverity::Error,
                OttavaIssueCode::LocoTickOutOfRange,
                Some(&span.span_id),
                None,
                Some(loco_tick),
                "显式 loco 回位记号位置不能早于八度记号结束位置",
            );
        }
        if span.loco_mode == LocoMode::ImplicitEnd {
            push_issue(
                issues,
                OttavaSeverity::Warning,
                OttavaIssueCode::RedundantLocoMarking,
                Some(&span.span_id),
                None,
                Some(loco_tick),
                "隐式结束模式下存在额外的显式 loco 位置标注",
            );
        }
    } else if span.loco_mode == LocoMode::ExplicitLoco {
        push_issue(
            issues,
            OttavaSeverity::Warning,
            OttavaIssueCode::MissingExplicitLoco,
            Some(&span.span_id),
            None,
            Some(span.end_tick),
            "显式回位模式未指定 loco 精确位置，将默认按结束位置回位",
        );
    }

    if !span.has_end_hook && span.loco_mode == LocoMode::ImplicitEnd {
        push_issue(
            issues,
            OttavaSeverity::Warning,
            OttavaIssueCode::MissingEndHook,
            Some(&span.span_id),
            None,
            Some(span.end_tick),
            "隐式结束的八度记号虚线缺少末端折钩",
        );
    }

    for &break_tick in &span.system_break_ticks {
        if break_tick <= span.start_tick || break_tick >= span.end_tick {
            push_issue(
                issues,
                OttavaSeverity::Error,
                OttavaIssueCode::InvalidSystemBreakTick,
                Some(&span.span_id),
                None,
                Some(break_tick),
                "换行续接位置必须严格位于八度记号起止跨度内部",
            );
        }
    }
}

fn validate_span_pairs(
    spans: &[OttavaSpan],
    policy: &OttavaPolicy,
    issues: &mut Vec<OttavaValidationIssue>,
) {
    for left_index in 0..spans.len() {
        for right_index in (left_index + 1)..spans.len() {
            let left = &spans[left_index];
            let right = &spans[right_index];
            if left.staff_id != right.staff_id {
                continue;
            }
            let same_voice_scope = left.voice_id.is_none()
                || right.voice_id.is_none()
                || left.voice_id == right.voice_id;
            if !same_voice_scope || !left.overlaps(right) {
                continue;
            }
            let is_nested = left.is_nested_inside(right) || right.is_nested_inside(left);
            if is_nested && left.kind != right.kind {
                if !policy.allow_nested_different_kind {
                    push_issue(
                        issues,
                        OttavaSeverity::Error,
                        OttavaIssueCode::NestedSpanNotAllowed,
                        Some(&right.span_id),
                        None,
                        Some(right.start_tick.max(left.start_tick)),
                        "当前策略禁止在同一谱表内嵌套不同类型的八度记号",
                    );
                }
            } else if !policy.allow_overlapping_same_staff {
                push_issue(
                    issues,
                    OttavaSeverity::Error,
                    OttavaIssueCode::OverlappingSpan,
                    Some(&right.span_id),
                    None,
                    Some(right.start_tick.max(left.start_tick)),
                    "同一谱表同一声部存在重叠的八度记号跨度",
                );
            }
        }
    }
}

fn update_staff_summary_spans(
    summaries: &mut BTreeMap<String, OttavaStaffSummary>,
    spans: &[OttavaSpan],
) {
    for span in spans {
        if span.staff_id.trim().is_empty() {
            continue;
        }
        let entry = summaries
            .entry(span.staff_id.clone())
            .or_insert_with(|| OttavaStaffSummary {
                staff_id: span.staff_id.clone(),
                span_count: 0,
                note_count: 0,
                shifted_note_count: 0,
                counts_by_kind: BTreeMap::new(),
                total_span_ticks: 0,
            });
        entry.span_count += 1;
        entry.total_span_ticks = entry.total_span_ticks.saturating_add(span.duration_ticks());
        let kind_key = span.kind.code().to_string();
        let count_entry = entry.counts_by_kind.entry(kind_key).or_insert(0);
        *count_entry += 1;
    }
}

pub fn validate_ottava_spec(
    spans: &[OttavaSpan],
    notes: &[OttavaNoteEvent],
    policy: &OttavaPolicy,
) -> OttavaValidationReport {
    let mut issues = Vec::new();
    let mut seen_ids = BTreeSet::new();
    for span in spans {
        validate_single_span(span, policy, &mut seen_ids, &mut issues);
    }
    validate_span_pairs(spans, policy, &mut issues);

    let mut staff_summaries = BTreeMap::new();
    update_staff_summary_spans(&mut staff_summaries, spans);

    let mut converted_notes = Vec::with_capacity(notes.len());
    let mut active_span_ids_by_tick: BTreeMap<u64, Vec<String>> = BTreeMap::new();

    for note in notes {
        let staff_entry = staff_summaries
            .entry(note.staff_id.clone())
            .or_insert_with(|| OttavaStaffSummary {
                staff_id: note.staff_id.clone(),
                span_count: 0,
                note_count: 0,
                shifted_note_count: 0,
                counts_by_kind: BTreeMap::new(),
                total_span_ticks: 0,
            });
        staff_entry.note_count += 1;

        if note.written_midi < policy.midi_min || note.written_midi > policy.midi_max {
            push_issue(
                &mut issues,
                OttavaSeverity::Error,
                OttavaIssueCode::WrittenPitchOutOfRange,
                None,
                Some(&note.note_id),
                Some(note.tick),
                "音符谱面 MIDI 音高超出策略允许范围",
            );
        }

        let active_span = match find_active_span_for_note(
            spans,
            &note.staff_id,
            note.voice_id.as_deref(),
            note.tick,
        ) {
            Ok(found) => found,
            Err(message) => {
                push_issue(
                    &mut issues,
                    OttavaSeverity::Error,
                    OttavaIssueCode::AmbiguousActiveSpan,
                    None,
                    Some(&note.note_id),
                    Some(note.tick),
                    &message,
                );
                None
            }
        };

        let applied_kind = active_span.map(|span| span.kind);
        let applied_span_id = active_span.map(|span| span.span_id.clone());
        let semitone_offset = applied_kind.map_or(0, |kind| kind.semitone_offset());

        if let Some(span_id) = &applied_span_id {
            staff_entry.shifted_note_count += 1;
            let list = active_span_ids_by_tick.entry(note.tick).or_default();
            if !list.contains(span_id) {
                list.push(span_id.clone());
            }
        }

        let sounding_midi = match apply_ottava_to_midi(
            note.written_midi,
            applied_kind,
            policy.midi_min,
            policy.midi_max,
        ) {
            Ok(value) => value,
            Err(message) => {
                push_issue(
                    &mut issues,
                    OttavaSeverity::Error,
                    OttavaIssueCode::SoundingPitchOutOfRange,
                    applied_span_id.as_deref(),
                    Some(&note.note_id),
                    Some(note.tick),
                    &message,
                );
                note.written_midi
            }
        };

        if let Some(expected) = note.expected_sounding_midi
            && expected != sounding_midi
        {
            push_issue(
                &mut issues,
                OttavaSeverity::Error,
                OttavaIssueCode::SoundingPitchMismatch,
                applied_span_id.as_deref(),
                Some(&note.note_id),
                Some(note.tick),
                "音符实际发音音高与八度记号换算结果不一致",
            );
        }

        let diatonic_sounding = match (note.diatonic_pitch, applied_kind) {
            (Some(written_pitch), Some(kind)) => match written_pitch.shift_by_ottava(kind) {
                Ok(shifted) => Some(shifted),
                Err(message) => {
                    if policy.strict_diatonic_bounds {
                        push_issue(
                            &mut issues,
                            OttavaSeverity::Error,
                            OttavaIssueCode::InvalidDiatonicPitch,
                            applied_span_id.as_deref(),
                            Some(&note.note_id),
                            Some(note.tick),
                            &message,
                        );
                    }
                    None
                }
            },
            (Some(written_pitch), None) => {
                if let Err(message) = written_pitch.to_midi() {
                    if policy.strict_diatonic_bounds {
                        push_issue(
                            &mut issues,
                            OttavaSeverity::Error,
                            OttavaIssueCode::InvalidDiatonicPitch,
                            None,
                            Some(&note.note_id),
                            Some(note.tick),
                            &message,
                        );
                    }
                    None
                } else {
                    Some(written_pitch)
                }
            }
            (None, _) => None,
        };

        converted_notes.push(ConvertedNotePitch {
            note_id: note.note_id.clone(),
            staff_id: note.staff_id.clone(),
            tick: note.tick,
            written_midi: note.written_midi,
            sounding_midi,
            applied_span_id,
            applied_kind,
            semitone_offset,
            diatonic_written: note.diatonic_pitch,
            diatonic_sounding,
        });
    }

    let error_count = issues
        .iter()
        .filter(|issue| issue.severity == OttavaSeverity::Error)
        .count();
    let warning_count = issues
        .iter()
        .filter(|issue| issue.severity == OttavaSeverity::Warning)
        .count();
    let loco_ticks = compute_loco_return_ticks(spans);

    OttavaValidationReport {
        valid: error_count == 0,
        issues,
        error_count,
        warning_count,
        converted_notes,
        staff_summaries,
        active_span_ids_by_tick,
        loco_ticks,
    }
}

#[cfg(test)]
mod tests;
