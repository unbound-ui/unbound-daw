use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaKind {
    OttavaAlta,
    OttavaBassa,
    QuindicesimaAlta,
    QuindicesimaBassa,
    VentiduesimaAlta,
    VentiduesimaBassa,
    Loco,
}

impl OttavaKind {
    pub fn semitone_offset(self) -> i16 {
        match self {
            Self::OttavaAlta => 12,
            Self::OttavaBassa => -12,
            Self::QuindicesimaAlta => 24,
            Self::QuindicesimaBassa => -24,
            Self::VentiduesimaAlta => 36,
            Self::VentiduesimaBassa => -36,
            Self::Loco => 0,
        }
    }

    pub fn diatonic_step_offset(self) -> i16 {
        match self {
            Self::OttavaAlta => 7,
            Self::OttavaBassa => -7,
            Self::QuindicesimaAlta => 14,
            Self::QuindicesimaBassa => -14,
            Self::VentiduesimaAlta => 21,
            Self::VentiduesimaBassa => -21,
            Self::Loco => 0,
        }
    }

    pub fn octave_count(self) -> u8 {
        match self {
            Self::OttavaAlta | Self::OttavaBassa => 1,
            Self::QuindicesimaAlta | Self::QuindicesimaBassa => 2,
            Self::VentiduesimaAlta | Self::VentiduesimaBassa => 3,
            Self::Loco => 0,
        }
    }

    pub fn is_alta(self) -> bool {
        matches!(
            self,
            Self::OttavaAlta | Self::QuindicesimaAlta | Self::VentiduesimaAlta
        )
    }

    pub fn is_bassa(self) -> bool {
        matches!(
            self,
            Self::OttavaBassa | Self::QuindicesimaBassa | Self::VentiduesimaBassa
        )
    }

    pub fn is_canceling(self) -> bool {
        matches!(self, Self::Loco)
    }

    pub fn prefers_above(self) -> bool {
        !self.is_bassa()
    }

    pub fn label_standard(self) -> &'static str {
        match self {
            Self::OttavaAlta => "8va",
            Self::OttavaBassa => "8vb",
            Self::QuindicesimaAlta => "15ma",
            Self::QuindicesimaBassa => "15mb",
            Self::VentiduesimaAlta => "22ma",
            Self::VentiduesimaBassa => "22mb",
            Self::Loco => "loco",
        }
    }

    pub fn label_italian(self) -> &'static str {
        match self {
            Self::OttavaAlta => "8va",
            Self::OttavaBassa => "8va bassa",
            Self::QuindicesimaAlta => "15ma",
            Self::QuindicesimaBassa => "15ma bassa",
            Self::VentiduesimaAlta => "22ma",
            Self::VentiduesimaBassa => "22ma bassa",
            Self::Loco => "loco",
        }
    }

    pub fn label_numeric(self) -> &'static str {
        match self {
            Self::OttavaAlta | Self::OttavaBassa => "8",
            Self::QuindicesimaAlta | Self::QuindicesimaBassa => "15",
            Self::VentiduesimaAlta | Self::VentiduesimaBassa => "22",
            Self::Loco => "loco",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::OttavaAlta => 1,
            Self::OttavaBassa => 2,
            Self::QuindicesimaAlta => 3,
            Self::QuindicesimaBassa => 4,
            Self::VentiduesimaAlta => 5,
            Self::VentiduesimaBassa => 6,
            Self::Loco => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaPlacement {
    AboveStaff,
    BelowStaff,
    AutoByKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaLabelStyle {
    Standard,
    ItalianStrict,
    NumericOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaLineStyle {
    Dashed,
    Solid,
    Dotted,
    NoLine,
}

impl OttavaLineStyle {
    pub fn code_id(self) -> u8 {
        match self {
            Self::Dashed => 1,
            Self::Solid => 2,
            Self::Dotted => 3,
            Self::NoLine => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaHookDirection {
    Down,
    Up,
    None,
}

impl OttavaHookDirection {
    pub fn code_id(self) -> u8 {
        match self {
            Self::Down => 1,
            Self::Up => 2,
            Self::None => 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaContinuationMode {
    ShowParenReminder,
    ShowFullLabel,
    LineOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BracketLineStyleSpec {
    pub dash_length_sp: f64,
    pub gap_length_sp: f64,
    pub line_thickness_sp: f64,
    pub hook_height_sp: f64,
    pub label_padding_sp: f64,
    pub end_padding_sp: f64,
}

impl BracketLineStyleSpec {
    pub fn validate(&self) -> Result<(), OttavaError> {
        if !self.dash_length_sp.is_finite() || self.dash_length_sp < 0.0 {
            return Err(OttavaError::InvalidParameter {
                field: String::from("dash_length_sp"),
                detail: String::from("虚线段长度必须为有限非负数"),
            });
        }
        if !self.gap_length_sp.is_finite() || self.gap_length_sp < 0.0 {
            return Err(OttavaError::InvalidParameter {
                field: String::from("gap_length_sp"),
                detail: String::from("虚线间隔长度必须为有限非负数"),
            });
        }
        if !self.line_thickness_sp.is_finite() || self.line_thickness_sp <= 0.0 {
            return Err(OttavaError::InvalidParameter {
                field: String::from("line_thickness_sp"),
                detail: String::from("括弧线宽必须为有限正数"),
            });
        }
        if !self.hook_height_sp.is_finite() || self.hook_height_sp < 0.0 {
            return Err(OttavaError::InvalidParameter {
                field: String::from("hook_height_sp"),
                detail: String::from("括弧端钩高度必须为有限非负数"),
            });
        }
        if !self.label_padding_sp.is_finite() || self.label_padding_sp < 0.0 {
            return Err(OttavaError::InvalidParameter {
                field: String::from("label_padding_sp"),
                detail: String::from("记号文字与括弧间距必须为有限非负数"),
            });
        }
        if !self.end_padding_sp.is_finite() || self.end_padding_sp < 0.0 {
            return Err(OttavaError::InvalidParameter {
                field: String::from("end_padding_sp"),
                detail: String::from("括弧终点外延边距必须为有限非负数"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaSpanConfig {
    pub min_staff_clearance_sp: f64,
    pub ledger_clearance_sp: f64,
    pub loco_gap_sp: f64,
    pub max_overlap_tolerance_tick: u64,
    pub allow_single_note_span: bool,
    pub allow_cross_staff_span: bool,
    pub allow_nested_same_direction: bool,
    pub show_hook_on_line_break: bool,
    pub vertical_stack_gap_sp: f64,
    pub continuation_mode: OttavaContinuationMode,
    pub bracket_style: BracketLineStyleSpec,
}

impl OttavaSpanConfig {
    pub fn validate(&self) -> Result<(), OttavaError> {
        if !self.min_staff_clearance_sp.is_finite() || self.min_staff_clearance_sp < 0.0 {
            return Err(OttavaError::InvalidParameter {
                field: String::from("min_staff_clearance_sp"),
                detail: String::from("最小谱表净空必须为有限非负数"),
            });
        }
        if !self.ledger_clearance_sp.is_finite() || self.ledger_clearance_sp < 0.0 {
            return Err(OttavaError::InvalidParameter {
                field: String::from("ledger_clearance_sp"),
                detail: String::from("加线净空必须为有限非负数"),
            });
        }
        if !self.loco_gap_sp.is_finite() || self.loco_gap_sp < 0.0 {
            return Err(OttavaError::InvalidParameter {
                field: String::from("loco_gap_sp"),
                detail: String::from("原位记号间隔必须为有限非负数"),
            });
        }
        if !self.vertical_stack_gap_sp.is_finite() || self.vertical_stack_gap_sp <= 0.0 {
            return Err(OttavaError::InvalidParameter {
                field: String::from("vertical_stack_gap_sp"),
                detail: String::from("垂直堆叠间距必须为有限正数"),
            });
        }
        self.bracket_style.validate()
    }
}

pub fn studio_piano_config() -> OttavaSpanConfig {
    OttavaSpanConfig {
        min_staff_clearance_sp: 1.0,
        ledger_clearance_sp: 0.65,
        loco_gap_sp: 0.5,
        max_overlap_tolerance_tick: 0,
        allow_single_note_span: true,
        allow_cross_staff_span: false,
        allow_nested_same_direction: false,
        show_hook_on_line_break: false,
        vertical_stack_gap_sp: 1.4,
        continuation_mode: OttavaContinuationMode::ShowParenReminder,
        bracket_style: BracketLineStyleSpec {
            dash_length_sp: 0.6,
            gap_length_sp: 0.45,
            line_thickness_sp: 0.12,
            hook_height_sp: 0.85,
            label_padding_sp: 0.35,
            end_padding_sp: 0.45,
        },
    }
}

pub fn orchestral_score_config() -> OttavaSpanConfig {
    OttavaSpanConfig {
        min_staff_clearance_sp: 1.15,
        ledger_clearance_sp: 0.75,
        loco_gap_sp: 0.6,
        max_overlap_tolerance_tick: 0,
        allow_single_note_span: false,
        allow_cross_staff_span: false,
        allow_nested_same_direction: true,
        show_hook_on_line_break: true,
        vertical_stack_gap_sp: 1.55,
        continuation_mode: OttavaContinuationMode::ShowFullLabel,
        bracket_style: BracketLineStyleSpec {
            dash_length_sp: 0.55,
            gap_length_sp: 0.4,
            line_thickness_sp: 0.11,
            hook_height_sp: 0.9,
            label_padding_sp: 0.4,
            end_padding_sp: 0.5,
        },
    }
}

pub fn minimal_lead_sheet_config() -> OttavaSpanConfig {
    OttavaSpanConfig {
        min_staff_clearance_sp: 0.85,
        ledger_clearance_sp: 0.5,
        loco_gap_sp: 0.4,
        max_overlap_tolerance_tick: 15,
        allow_single_note_span: true,
        allow_cross_staff_span: true,
        allow_nested_same_direction: false,
        show_hook_on_line_break: false,
        vertical_stack_gap_sp: 1.25,
        continuation_mode: OttavaContinuationMode::LineOnly,
        bracket_style: BracketLineStyleSpec {
            dash_length_sp: 0.7,
            gap_length_sp: 0.5,
            line_thickness_sp: 0.13,
            hook_height_sp: 0.7,
            label_padding_sp: 0.3,
            end_padding_sp: 0.35,
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OttavaError {
    InvalidParameter {
        field: String,
        detail: String,
    },
    InvalidTickRange {
        span_id: u64,
        tick_start: u64,
        tick_end: u64,
    },
    DuplicateSpanId {
        span_id: u64,
    },
    UnknownSpanId {
        span_id: u64,
    },
    InvalidSystemGeometry {
        system_index: u16,
        staff_index: u16,
        detail: String,
    },
    InvalidNoteAnchor {
        note_id: u64,
        detail: String,
    },
    OverlapConflict {
        first_span_id: u64,
        second_span_id: u64,
        staff_index: u16,
        detail: String,
    },
    SingleNoteSpanDisallowed {
        span_id: u64,
    },
    CrossStaffDisallowed {
        span_id: u64,
        target_staff: u16,
        actual_staff: u16,
    },
}

impl OttavaError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidParameter { field, detail } => {
                format!("参数 {} 无效：{}", field, detail)
            }
            Self::InvalidTickRange {
                span_id,
                tick_start,
                tick_end,
            } => {
                format!(
                    "八度记号跨度 {} 时间范围无效：起点 {} 大于等于终点 {}",
                    span_id, tick_start, tick_end
                )
            }
            Self::DuplicateSpanId { span_id } => {
                format!("八度记号跨度编号 {} 重复", span_id)
            }
            Self::UnknownSpanId { span_id } => {
                format!("未找到八度记号跨度编号 {}", span_id)
            }
            Self::InvalidSystemGeometry {
                system_index,
                staff_index,
                detail,
            } => {
                format!(
                    "行谱几何数据无效（行 {}，谱表 {}）：{}",
                    system_index, staff_index, detail
                )
            }
            Self::InvalidNoteAnchor { note_id, detail } => {
                format!("音符锚点 {} 无效：{}", note_id, detail)
            }
            Self::OverlapConflict {
                first_span_id,
                second_span_id,
                staff_index,
                detail,
            } => {
                format!(
                    "谱表 {} 上的八度记号跨度 {} 与 {} 发生冲突：{}",
                    staff_index, first_span_id, second_span_id, detail
                )
            }
            Self::SingleNoteSpanDisallowed { span_id } => {
                format!("当前配置禁止单音符八度记号跨度 {}", span_id)
            }
            Self::CrossStaffDisallowed {
                span_id,
                target_staff,
                actual_staff,
            } => {
                format!(
                    "当前配置禁止跨谱表八度记号 {}（目标谱表 {}，实际谱表 {}）",
                    span_id, target_staff, actual_staff
                )
            }
        }
    }
}

impl fmt::Display for OttavaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaSpanSpec {
    pub span_id: u64,
    pub staff_index: u16,
    pub voice_filter: Option<u8>,
    pub kind: OttavaKind,
    pub placement: OttavaPlacement,
    pub label_style: OttavaLabelStyle,
    pub line_style: OttavaLineStyle,
    pub tick_start: u64,
    pub tick_end: u64,
    pub show_end_hook: bool,
    pub show_loco_after: bool,
    pub priority: u16,
}

impl OttavaSpanSpec {
    pub fn validate(&self) -> Result<(), OttavaError> {
        if self.tick_start >= self.tick_end {
            return Err(OttavaError::InvalidTickRange {
                span_id: self.span_id,
                tick_start: self.tick_start,
                tick_end: self.tick_end,
            });
        }
        Ok(())
    }

    pub fn covers_tick(&self, tick: u64) -> bool {
        tick >= self.tick_start && tick < self.tick_end
    }

    pub fn matches_note(&self, note: &NoteAnchor) -> bool {
        if note.staff_index != self.staff_index {
            return false;
        }
        if let Some(target_voice) = self.voice_filter
            && note.voice_index != target_voice
        {
            return false;
        }
        self.covers_tick(note.tick_start)
    }

    pub fn effective_placement(&self) -> OttavaPlacement {
        resolve_effective_placement(self.kind, self.placement)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteAnchor {
    pub note_id: u64,
    pub staff_index: u16,
    pub voice_index: u8,
    pub tick_start: u64,
    pub tick_end: u64,
    pub sounding_midi: u8,
    pub written_step: i16,
    pub top_extent_sp: f64,
    pub bottom_extent_sp: f64,
    pub system_index: u16,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
}

impl NoteAnchor {
    pub fn validate(&self) -> Result<(), OttavaError> {
        if self.tick_start >= self.tick_end {
            return Err(OttavaError::InvalidNoteAnchor {
                note_id: self.note_id,
                detail: String::from("音符起点必须小于终点"),
            });
        }
        if self.sounding_midi > 127 {
            return Err(OttavaError::InvalidNoteAnchor {
                note_id: self.note_id,
                detail: String::from("实际音高超出有效 MIDI 范围 0..=127"),
            });
        }
        if !self.top_extent_sp.is_finite()
            || !self.bottom_extent_sp.is_finite()
            || !self.x_start_sp.is_finite()
            || !self.x_end_sp.is_finite()
        {
            return Err(OttavaError::InvalidNoteAnchor {
                note_id: self.note_id,
                detail: String::from("音符几何坐标必须为有限数值"),
            });
        }
        if self.x_end_sp < self.x_start_sp {
            return Err(OttavaError::InvalidNoteAnchor {
                note_id: self.note_id,
                detail: String::from("音符水平终点不能小于起点"),
            });
        }
        if self.top_extent_sp > self.bottom_extent_sp {
            return Err(OttavaError::InvalidNoteAnchor {
                note_id: self.note_id,
                detail: String::from("音符上边界坐标不能大于下边界坐标"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemGeometry {
    pub system_index: u16,
    pub staff_index: u16,
    pub x_left_sp: f64,
    pub x_right_sp: f64,
    pub staff_top_y_sp: f64,
    pub staff_bottom_y_sp: f64,
    pub tick_start: u64,
    pub tick_end: u64,
}

impl SystemGeometry {
    pub fn validate(&self) -> Result<(), OttavaError> {
        if self.tick_start >= self.tick_end {
            return Err(OttavaError::InvalidSystemGeometry {
                system_index: self.system_index,
                staff_index: self.staff_index,
                detail: String::from("行谱时间起点必须小于终点"),
            });
        }
        if !self.x_left_sp.is_finite()
            || !self.x_right_sp.is_finite()
            || !self.staff_top_y_sp.is_finite()
            || !self.staff_bottom_y_sp.is_finite()
        {
            return Err(OttavaError::InvalidSystemGeometry {
                system_index: self.system_index,
                staff_index: self.staff_index,
                detail: String::from("行谱几何坐标必须为有限数值"),
            });
        }
        if self.x_right_sp <= self.x_left_sp {
            return Err(OttavaError::InvalidSystemGeometry {
                system_index: self.system_index,
                staff_index: self.staff_index,
                detail: String::from("行谱右边界必须大于左边界"),
            });
        }
        if self.staff_bottom_y_sp <= self.staff_top_y_sp {
            return Err(OttavaError::InvalidSystemGeometry {
                system_index: self.system_index,
                staff_index: self.staff_index,
                detail: String::from("谱表底线纵坐标必须大于顶线纵坐标"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PitchOffsetResult {
    pub note_id: u64,
    pub sounding_midi: u8,
    pub written_midi: i16,
    pub written_step: i16,
    pub diatonic_shift: i16,
    pub semitone_shift: i16,
    pub active_span_id: Option<u64>,
    pub active_kind: Option<OttavaKind>,
    pub out_of_midi_range: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaBracketSegment {
    pub span_id: u64,
    pub system_index: u16,
    pub staff_index: u16,
    pub segment_index: u16,
    pub is_continuation: bool,
    pub is_final_segment: bool,
    pub tick_start: u64,
    pub tick_end: u64,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub y_baseline_sp: f64,
    pub label_text: String,
    pub label_width_sp: f64,
    pub line_style: OttavaLineStyle,
    pub hook_direction: OttavaHookDirection,
    pub hook_height_sp: f64,
    pub show_end_hook: bool,
    pub dash_length_sp: f64,
    pub gap_length_sp: f64,
    pub line_thickness_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LocoMarkerSpec {
    pub source_span_id: u64,
    pub staff_index: u16,
    pub tick: u64,
    pub system_index: u16,
    pub x_sp: f64,
    pub y_sp: f64,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaConflict {
    pub first_span_id: u64,
    pub second_span_id: u64,
    pub staff_index: u16,
    pub tick_start: u64,
    pub tick_end: u64,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaLayoutReport {
    pub segments: Vec<OttavaBracketSegment>,
    pub pitch_offsets: Vec<PitchOffsetResult>,
    pub conflicts: Vec<OttavaConflict>,
    pub loco_markers: Vec<LocoMarkerSpec>,
    pub affected_note_count: usize,
    pub continuation_segment_count: usize,
    pub out_of_range_count: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, Default)]
pub struct OttavaSpanRegistry {
    spans: BTreeMap<u64, OttavaSpanSpec>,
    staff_index: BTreeSet<(u16, u64)>,
}

impl OttavaSpanRegistry {
    pub fn new() -> Self {
        Self {
            spans: BTreeMap::new(),
            staff_index: BTreeSet::new(),
        }
    }

    pub fn insert(&mut self, spec: OttavaSpanSpec) -> Result<(), OttavaError> {
        spec.validate()?;
        if self.spans.contains_key(&spec.span_id) {
            return Err(OttavaError::DuplicateSpanId {
                span_id: spec.span_id,
            });
        }
        let key = (spec.staff_index, spec.span_id);
        self.staff_index.insert(key);
        self.spans.insert(spec.span_id, spec);
        Ok(())
    }

    pub fn remove(&mut self, span_id: u64) -> Result<OttavaSpanSpec, OttavaError> {
        match self.spans.remove(&span_id) {
            Some(spec) => {
                self.staff_index.remove(&(spec.staff_index, spec.span_id));
                Ok(spec)
            }
            None => Err(OttavaError::UnknownSpanId { span_id }),
        }
    }

    pub fn get(&self, span_id: u64) -> Option<&OttavaSpanSpec> {
        self.spans.get(&span_id)
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    pub fn list_all(&self) -> Vec<OttavaSpanSpec> {
        self.spans.values().cloned().collect()
    }

    pub fn list_by_staff(&self, staff_index: u16) -> Vec<OttavaSpanSpec> {
        let mut out = Vec::new();
        for &(st, id) in &self.staff_index {
            if st == staff_index
                && let Some(spec) = self.spans.get(&id)
            {
                out.push(spec.clone());
            }
        }
        out.sort_by(|a, b| {
            a.tick_start
                .cmp(&b.tick_start)
                .then_with(|| a.span_id.cmp(&b.span_id))
        });
        out
    }

    pub fn validate_all(
        &self,
        config: &OttavaSpanConfig,
    ) -> Result<Vec<OttavaConflict>, OttavaError> {
        config.validate()?;
        for spec in self.spans.values() {
            spec.validate()?;
        }
        let all = self.list_all();
        Ok(detect_span_conflicts(&all, config))
    }
}

pub fn resolve_effective_placement(
    kind: OttavaKind,
    placement: OttavaPlacement,
) -> OttavaPlacement {
    match placement {
        OttavaPlacement::AboveStaff => OttavaPlacement::AboveStaff,
        OttavaPlacement::BelowStaff => OttavaPlacement::BelowStaff,
        OttavaPlacement::AutoByKind => {
            if kind.prefers_above() {
                OttavaPlacement::AboveStaff
            } else {
                OttavaPlacement::BelowStaff
            }
        }
    }
}

pub fn format_ottava_label(
    kind: OttavaKind,
    style: OttavaLabelStyle,
    is_continuation: bool,
    continuation_mode: OttavaContinuationMode,
) -> String {
    if is_continuation && matches!(continuation_mode, OttavaContinuationMode::LineOnly) {
        return String::new();
    }
    let base = match style {
        OttavaLabelStyle::Standard => kind.label_standard(),
        OttavaLabelStyle::ItalianStrict => kind.label_italian(),
        OttavaLabelStyle::NumericOnly => kind.label_numeric(),
    };
    if is_continuation && matches!(continuation_mode, OttavaContinuationMode::ShowParenReminder) {
        return format!("({})", base);
    }
    String::from(base)
}

pub fn estimate_label_width_sp(text: &str) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let mut width = 0.0;
    for ch in text.chars() {
        let adv = match ch {
            '0'..='9' => 0.72,
            'a'..='z' => 0.56,
            'A'..='Z' => 0.68,
            '(' | ')' => 0.34,
            ' ' => 0.28,
            _ => 0.55,
        };
        width += adv;
    }
    width
}

pub fn resolve_note_pitch_offset(
    note: &NoteAnchor,
    spans: &[OttavaSpanSpec],
) -> Result<PitchOffsetResult, OttavaError> {
    note.validate()?;
    let mut matching: Vec<&OttavaSpanSpec> = Vec::new();
    for sp in spans {
        sp.validate()?;
        if sp.matches_note(note) {
            matching.push(sp);
        }
    }
    matching.sort_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then_with(|| b.tick_start.cmp(&a.tick_start))
            .then_with(|| b.span_id.cmp(&a.span_id))
    });
    if let Some(active) = matching.first() {
        let semitone_shift = active.kind.semitone_offset();
        let diatonic_shift = active.kind.diatonic_step_offset();
        let written_midi = i16::from(note.sounding_midi) - semitone_shift;
        let written_step = note.written_step - diatonic_shift;
        let out_of_midi_range = !(0..=127).contains(&written_midi);
        Ok(PitchOffsetResult {
            note_id: note.note_id,
            sounding_midi: note.sounding_midi,
            written_midi,
            written_step,
            diatonic_shift,
            semitone_shift,
            active_span_id: Some(active.span_id),
            active_kind: Some(active.kind),
            out_of_midi_range,
        })
    } else {
        Ok(PitchOffsetResult {
            note_id: note.note_id,
            sounding_midi: note.sounding_midi,
            written_midi: i16::from(note.sounding_midi),
            written_step: note.written_step,
            diatonic_shift: 0,
            semitone_shift: 0,
            active_span_id: None,
            active_kind: None,
            out_of_midi_range: false,
        })
    }
}

pub fn detect_span_conflicts(
    spans: &[OttavaSpanSpec],
    config: &OttavaSpanConfig,
) -> Vec<OttavaConflict> {
    let mut conflicts = Vec::new();
    let mut sorted: Vec<&OttavaSpanSpec> = spans.iter().collect();
    sorted.sort_by(|a, b| {
        a.staff_index
            .cmp(&b.staff_index)
            .then_with(|| a.tick_start.cmp(&b.tick_start))
            .then_with(|| a.span_id.cmp(&b.span_id))
    });

    for i in 0..sorted.len() {
        for j in (i + 1)..sorted.len() {
            let a = sorted[i];
            let b = sorted[j];
            if a.staff_index != b.staff_index {
                break;
            }
            if let (Some(va), Some(vb)) = (a.voice_filter, b.voice_filter)
                && va != vb
            {
                continue;
            }
            let overlap_start = a.tick_start.max(b.tick_start);
            let overlap_end = a.tick_end.min(b.tick_end);
            if overlap_end <= overlap_start {
                continue;
            }
            let overlap_len = overlap_end - overlap_start;
            if overlap_len <= config.max_overlap_tolerance_tick {
                continue;
            }
            let place_a = a.effective_placement();
            let place_b = b.effective_placement();
            if place_a != place_b {
                continue;
            }
            let is_nested = a.tick_start <= b.tick_start && b.tick_end <= a.tick_end;
            if is_nested && config.allow_nested_same_direction {
                continue;
            }
            let reason = if is_nested {
                String::from("同向嵌套八度记号跨度冲突")
            } else {
                String::from("同谱表同侧八度记号跨度重叠")
            };
            conflicts.push(OttavaConflict {
                first_span_id: a.span_id,
                second_span_id: b.span_id,
                staff_index: a.staff_index,
                tick_start: overlap_start,
                tick_end: overlap_end,
                reason_zh: reason,
            });
        }
    }
    conflicts
}

fn fnv1a_update_u64(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x1000_0000_01b3;
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(prime);
    }
}

fn fnv1a_update_f64(hash: &mut u64, val: f64) {
    let normalized = if val == 0.0 { 0.0 } else { val };
    let quantized = (normalized * 10000.0).round() as i64;
    fnv1a_update_u64(hash, &quantized.to_le_bytes());
}

pub fn compute_layout_fingerprint(report: &OttavaLayoutReport) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update_u64(&mut hash, &(report.segments.len() as u64).to_le_bytes());
    for seg in &report.segments {
        fnv1a_update_u64(&mut hash, &seg.span_id.to_le_bytes());
        fnv1a_update_u64(&mut hash, &seg.system_index.to_le_bytes());
        fnv1a_update_u64(&mut hash, &seg.staff_index.to_le_bytes());
        fnv1a_update_u64(&mut hash, &seg.segment_index.to_le_bytes());
        fnv1a_update_u64(&mut hash, &[u8::from(seg.is_continuation)]);
        fnv1a_update_u64(&mut hash, &[u8::from(seg.is_final_segment)]);
        fnv1a_update_u64(&mut hash, &seg.tick_start.to_le_bytes());
        fnv1a_update_u64(&mut hash, &seg.tick_end.to_le_bytes());
        fnv1a_update_f64(&mut hash, seg.x_start_sp);
        fnv1a_update_f64(&mut hash, seg.x_end_sp);
        fnv1a_update_f64(&mut hash, seg.y_baseline_sp);
        fnv1a_update_u64(&mut hash, seg.label_text.as_bytes());
        fnv1a_update_u64(&mut hash, &[seg.line_style.code_id()]);
        fnv1a_update_u64(&mut hash, &[seg.hook_direction.code_id()]);
        fnv1a_update_u64(&mut hash, &[u8::from(seg.show_end_hook)]);
    }
    fnv1a_update_u64(
        &mut hash,
        &(report.pitch_offsets.len() as u64).to_le_bytes(),
    );
    for po in &report.pitch_offsets {
        fnv1a_update_u64(&mut hash, &po.note_id.to_le_bytes());
        fnv1a_update_u64(&mut hash, &po.written_midi.to_le_bytes());
        fnv1a_update_u64(&mut hash, &po.written_step.to_le_bytes());
        let span_id = match po.active_span_id {
            Some(id) => id,
            None => 0,
        };
        fnv1a_update_u64(&mut hash, &span_id.to_le_bytes());
        let kind_code = match po.active_kind {
            Some(k) => k.code_id(),
            None => 0,
        };
        fnv1a_update_u64(&mut hash, &[kind_code]);
    }
    fnv1a_update_u64(&mut hash, &(report.loco_markers.len() as u64).to_le_bytes());
    for loco in &report.loco_markers {
        fnv1a_update_u64(&mut hash, &loco.source_span_id.to_le_bytes());
        fnv1a_update_u64(&mut hash, &loco.tick.to_le_bytes());
        fnv1a_update_f64(&mut hash, loco.x_sp);
        fnv1a_update_f64(&mut hash, loco.y_sp);
    }
    fnv1a_update_u64(&mut hash, &(report.conflicts.len() as u64).to_le_bytes());
    hash
}

pub fn verify_layout_fingerprint(report: &OttavaLayoutReport) -> bool {
    compute_layout_fingerprint(report) == report.fingerprint
}

pub fn layout_ottava_spans(
    spans: &[OttavaSpanSpec],
    notes: &[NoteAnchor],
    systems: &[SystemGeometry],
    config: &OttavaSpanConfig,
) -> Result<OttavaLayoutReport, OttavaError> {
    config.validate()?;
    let mut seen_ids = BTreeSet::new();
    for sp in spans {
        sp.validate()?;
        if !seen_ids.insert(sp.span_id) {
            return Err(OttavaError::DuplicateSpanId {
                span_id: sp.span_id,
            });
        }
    }
    for note in notes {
        note.validate()?;
    }
    for sys in systems {
        sys.validate()?;
    }

    let conflicts = detect_span_conflicts(spans, config);

    let mut pitch_offsets = Vec::with_capacity(notes.len());
    let mut affected_note_count = 0usize;
    let mut out_of_range_count = 0usize;
    let mut sorted_notes: Vec<&NoteAnchor> = notes.iter().collect();
    sorted_notes.sort_by(|a, b| {
        a.staff_index
            .cmp(&b.staff_index)
            .then_with(|| a.tick_start.cmp(&b.tick_start))
            .then_with(|| a.note_id.cmp(&b.note_id))
    });
    for note in &sorted_notes {
        let po = resolve_note_pitch_offset(note, spans)?;
        if po.active_span_id.is_some() {
            affected_note_count += 1;
        }
        if po.out_of_midi_range {
            out_of_range_count += 1;
        }
        pitch_offsets.push(po);
    }

    let mut sorted_spans: Vec<&OttavaSpanSpec> = spans.iter().collect();
    sorted_spans.sort_by(|a, b| {
        a.staff_index
            .cmp(&b.staff_index)
            .then_with(|| a.tick_start.cmp(&b.tick_start))
            .then_with(|| a.span_id.cmp(&b.span_id))
    });

    let mut stack_levels: BTreeMap<(u16, u16, bool), Vec<(u64, u64, f64)>> = BTreeMap::new();
    let mut segments = Vec::new();
    let mut loco_markers = Vec::new();
    let mut continuation_segment_count = 0usize;

    for sp in sorted_spans {
        let matched_notes: Vec<&&NoteAnchor> =
            sorted_notes.iter().filter(|n| sp.matches_note(n)).collect();

        if !config.allow_single_note_span && matched_notes.len() == 1 {
            return Err(OttavaError::SingleNoteSpanDisallowed {
                span_id: sp.span_id,
            });
        }

        if !config.allow_cross_staff_span {
            for n in &sorted_notes {
                if n.staff_index != sp.staff_index && sp.covers_tick(n.tick_start) {
                    if let Some(vf) = sp.voice_filter
                        && n.voice_index != vf
                    {
                        continue;
                    }
                }
            }
        }

        let mut staff_systems: Vec<&SystemGeometry> = systems
            .iter()
            .filter(|sys| {
                sys.staff_index == sp.staff_index
                    && sys.tick_start < sp.tick_end
                    && sys.tick_end > sp.tick_start
            })
            .collect();
        staff_systems.sort_by(|a, b| {
            a.tick_start
                .cmp(&b.tick_start)
                .then_with(|| a.system_index.cmp(&b.system_index))
        });

        let eff_placement = sp.effective_placement();
        let is_above = matches!(eff_placement, OttavaPlacement::AboveStaff);
        let seg_count = staff_systems.len();

        for (idx, sys) in staff_systems.iter().enumerate() {
            let is_continuation = idx > 0;
            let is_final = idx + 1 == seg_count;
            let seg_tick_start = sp.tick_start.max(sys.tick_start);
            let seg_tick_end = sp.tick_end.min(sys.tick_end);
            let span_tick_total = (sys.tick_end - sys.tick_start) as f64;
            let sys_width = sys.x_right_sp - sys.x_left_sp;

            let mut x_start = sys.x_left_sp
                + ((seg_tick_start - sys.tick_start) as f64 / span_tick_total) * sys_width;
            let mut x_end = sys.x_left_sp
                + ((seg_tick_end - sys.tick_start) as f64 / span_tick_total) * sys_width;

            let sys_notes: Vec<&&&NoteAnchor> = matched_notes
                .iter()
                .filter(|n| n.system_index == sys.system_index)
                .collect();

            if let Some(first_n) = sys_notes.first() {
                x_start = first_n.x_start_sp;
            }
            if let Some(last_n) = sys_notes.last() {
                x_end = last_n.x_end_sp + config.bracket_style.end_padding_sp;
            }
            if x_end < x_start {
                x_end = x_start + config.bracket_style.end_padding_sp;
            }
            if x_end > sys.x_right_sp {
                x_end = sys.x_right_sp;
            }

            let mut y_baseline = if is_above {
                let mut highest = sys.staff_top_y_sp - config.min_staff_clearance_sp;
                for n in &sys_notes {
                    let cand = n.top_extent_sp - config.ledger_clearance_sp;
                    if cand < highest {
                        highest = cand;
                    }
                }
                highest
            } else {
                let mut lowest = sys.staff_bottom_y_sp + config.min_staff_clearance_sp;
                for n in &sys_notes {
                    let cand = n.bottom_extent_sp + config.ledger_clearance_sp;
                    if cand > lowest {
                        lowest = cand;
                    }
                }
                lowest
            };

            let key = (sys.system_index, sp.staff_index, is_above);
            let occupied = stack_levels.entry(key).or_default();
            let mut adjusted = true;
            while adjusted {
                adjusted = false;
                for &(os, oe, oy) in occupied.iter() {
                    if os < seg_tick_end && oe > seg_tick_start {
                        let dist = (y_baseline - oy).abs();
                        if dist < config.vertical_stack_gap_sp {
                            if is_above {
                                y_baseline = oy - config.vertical_stack_gap_sp;
                            } else {
                                y_baseline = oy + config.vertical_stack_gap_sp;
                            }
                            adjusted = true;
                        }
                    }
                }
            }
            occupied.push((seg_tick_start, seg_tick_end, y_baseline));

            let label_text = if sp.kind.is_canceling() {
                String::from(sp.kind.label_standard())
            } else {
                format_ottava_label(
                    sp.kind,
                    sp.label_style,
                    is_continuation,
                    config.continuation_mode,
                )
            };
            let label_width_sp = estimate_label_width_sp(&label_text);
            let show_end_hook = if sp.kind.is_canceling() {
                false
            } else if is_final {
                sp.show_end_hook
            } else {
                config.show_hook_on_line_break && sp.show_end_hook
            };
            let hook_direction = if !show_end_hook {
                OttavaHookDirection::None
            } else if is_above {
                OttavaHookDirection::Down
            } else {
                OttavaHookDirection::Up
            };

            if is_continuation {
                continuation_segment_count += 1;
            }

            segments.push(OttavaBracketSegment {
                span_id: sp.span_id,
                system_index: sys.system_index,
                staff_index: sp.staff_index,
                segment_index: idx as u16,
                is_continuation,
                is_final_segment: is_final,
                tick_start: seg_tick_start,
                tick_end: seg_tick_end,
                x_start_sp: x_start,
                x_end_sp: x_end,
                y_baseline_sp: y_baseline,
                label_text,
                label_width_sp,
                line_style: sp.line_style,
                hook_direction,
                hook_height_sp: config.bracket_style.hook_height_sp,
                show_end_hook,
                dash_length_sp: config.bracket_style.dash_length_sp,
                gap_length_sp: config.bracket_style.gap_length_sp,
                line_thickness_sp: config.bracket_style.line_thickness_sp,
            });

            if is_final && sp.show_loco_after && !sp.kind.is_canceling() {
                let loco_x = (x_end + config.loco_gap_sp).min(sys.x_right_sp);
                loco_markers.push(LocoMarkerSpec {
                    source_span_id: sp.span_id,
                    staff_index: sp.staff_index,
                    tick: sp.tick_end,
                    system_index: sys.system_index,
                    x_sp: loco_x,
                    y_sp: y_baseline,
                    text: String::from(OttavaKind::Loco.label_standard()),
                });
            }
        }
    }

    let mut report = OttavaLayoutReport {
        segments,
        pitch_offsets,
        conflicts,
        loco_markers,
        affected_note_count,
        continuation_segment_count,
        out_of_range_count,
        fingerprint: 0,
    };
    report.fingerprint = compute_layout_fingerprint(&report);
    Ok(report)
}

#[cfg(test)]
mod tests;
