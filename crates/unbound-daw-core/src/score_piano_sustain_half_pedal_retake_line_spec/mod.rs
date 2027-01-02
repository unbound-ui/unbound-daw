use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalNotationStyle {
    LineAndBracket,
    PedAndAsterisk,
    BracketOnly,
    AbbreviatedLine,
}

impl PedalNotationStyle {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::LineAndBracket => "延音线与收尾钩",
            Self::PedAndAsterisk => "传统延音字标与星号",
            Self::BracketOnly => "纯方括号延音线",
            Self::AbbreviatedLine => "简写延音线",
        }
    }

    pub fn opening_glyph(self) -> &'static str {
        match self {
            Self::LineAndBracket | Self::PedAndAsterisk => "Ped.",
            Self::BracketOnly => "",
            Self::AbbreviatedLine => "P.",
        }
    }

    pub fn closing_glyph(self) -> &'static str {
        match self {
            Self::PedAndAsterisk => "*",
            Self::LineAndBracket | Self::BracketOnly | Self::AbbreviatedLine => "",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HalfPedalMarkStyle {
    TextFracHalf,
    UnicodeHalfGlyph,
    DashedLineSegment,
    VerticalDepthBracket,
}

impl HalfPedalMarkStyle {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::TextFracHalf => "文本分数半踏板",
            Self::UnicodeHalfGlyph => "二分之一符号半踏板",
            Self::DashedLineSegment => "虚线半踏板",
            Self::VerticalDepthBracket => "深度阶梯折线半踏板",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetakeNotchStyle {
    InvertedV,
    SteppedHook,
    GapSplit,
}

impl RetakeNotchStyle {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::InvertedV => "倒尖角换踏板缺口",
            Self::SteppedHook => "双竖钩换踏板",
            Self::GapSplit => "留白断开换踏板",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalEventKind {
    Depress,
    HalfPedal,
    QuarterPedal,
    Retake,
    GradualRelease,
    GradualDepress,
    Release,
    Continuation,
}

impl PedalEventKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Depress => "完全踩下",
            Self::HalfPedal => "半踏板",
            Self::QuarterPedal => "四分之一浅踏板",
            Self::Retake => "换踏板",
            Self::GradualRelease => "渐放踏板",
            Self::GradualDepress => "渐踩踏板",
            Self::Release => "完全松开",
            Self::Continuation => "跨行延续",
        }
    }

    pub fn is_active(self) -> bool {
        !matches!(self, Self::Release)
    }

    pub fn is_partial(self) -> bool {
        matches!(self, Self::HalfPedal | Self::QuarterPedal)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalHookDirection {
    Up,
    Down,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalLineStroke {
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ObstacleKind {
    NoteheadOrLedger,
    DynamicMark,
    LyricSyllable,
    FingerNumber,
    Articulation,
    OtherLine,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalDiagnosticCode {
    InvalidSpecParameter,
    InvalidEventOrder,
    InvalidHalfPedalDepth,
    UnclosedPedalSpan,
    OrphanReleaseEvent,
    RetakeTooClose,
    CollisionWithNoteheadOrBeam,
    CollisionWithDynamic,
    CollisionWithLyric,
    InsufficientVerticalClearance,
    SystemBreakSplitApplied,
    DepthLevelClamped,
    SpanBelowMinimumWidth,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedalSpecError {
    pub code: PedalDiagnosticCode,
    pub message: String,
}

impl PedalSpecError {
    pub fn new(code: PedalDiagnosticCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl fmt::Display for PedalSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for PedalSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalLineSpec {
    pub ppq: u32,
    pub notation_style: PedalNotationStyle,
    pub half_pedal_style: HalfPedalMarkStyle,
    pub retake_style: RetakeNotchStyle,
    pub line_thickness_sp: f64,
    pub hook_height_sp: f64,
    pub hook_direction: PedalHookDirection,
    pub retake_notch_width_sp: f64,
    pub retake_notch_height_sp: f64,
    pub min_retake_gap_ticks: u64,
    pub min_span_width_sp: f64,
    pub base_offset_below_staff_sp: f64,
    pub clearance_from_note_sp: f64,
    pub clearance_from_dynamic_sp: f64,
    pub clearance_from_lyric_sp: f64,
    pub system_break_left_overhang_sp: f64,
    pub system_break_right_overhang_sp: f64,
    pub half_pedal_depth_min: f64,
    pub half_pedal_depth_max: f64,
    pub half_pedal_step_lift_sp: f64,
    pub quarter_pedal_threshold: f64,
    pub dash_length_sp: f64,
    pub dash_gap_sp: f64,
    pub max_vertical_shift_sp: f64,
    pub align_across_system: bool,
    pub show_parenthesized_ped_on_break: bool,
    pub allow_implicit_end_at_barline: bool,
}

impl Default for PedalLineSpec {
    fn default() -> Self {
        Self {
            ppq: 960,
            notation_style: PedalNotationStyle::LineAndBracket,
            half_pedal_style: HalfPedalMarkStyle::DashedLineSegment,
            retake_style: RetakeNotchStyle::InvertedV,
            line_thickness_sp: 0.125,
            hook_height_sp: 0.85,
            hook_direction: PedalHookDirection::Up,
            retake_notch_width_sp: 0.90,
            retake_notch_height_sp: 0.70,
            min_retake_gap_ticks: 60,
            min_span_width_sp: 1.20,
            base_offset_below_staff_sp: 2.20,
            clearance_from_note_sp: 0.75,
            clearance_from_dynamic_sp: 0.65,
            clearance_from_lyric_sp: 0.80,
            system_break_left_overhang_sp: 0.65,
            system_break_right_overhang_sp: 0.55,
            half_pedal_depth_min: 0.15,
            half_pedal_depth_max: 0.85,
            half_pedal_step_lift_sp: 0.45,
            quarter_pedal_threshold: 0.35,
            dash_length_sp: 0.65,
            dash_gap_sp: 0.40,
            max_vertical_shift_sp: 6.00,
            align_across_system: true,
            show_parenthesized_ped_on_break: true,
            allow_implicit_end_at_barline: true,
        }
    }
}

impl PedalLineSpec {
    pub fn validate(&self) -> Result<(), PedalSpecError> {
        if !(96..=3840).contains(&self.ppq) {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidSpecParameter,
                "每四分音符刻度数必须在 96 到 3840 之间",
            ));
        }
        check_range(
            self.line_thickness_sp,
            0.05,
            0.50,
            "延音线条粗细必须在 0.05 到 0.50 谱间之间",
        )?;
        check_range(
            self.hook_height_sp,
            0.30,
            2.50,
            "收尾钩高度必须在 0.30 到 2.50 谱间之间",
        )?;
        check_range(
            self.retake_notch_width_sp,
            0.30,
            2.50,
            "换踏板缺口宽度必须在 0.30 到 2.50 谱间之间",
        )?;
        check_range(
            self.retake_notch_height_sp,
            0.25,
            2.00,
            "换踏板缺口高度必须在 0.25 到 2.00 谱间之间",
        )?;
        check_range(
            self.min_span_width_sp,
            0.40,
            6.00,
            "最小延音段宽度必须在 0.40 到 6.00 谱间之间",
        )?;
        check_range(
            self.base_offset_below_staff_sp,
            0.80,
            8.00,
            "谱表下方基准偏移必须在 0.80 到 8.00 谱间之间",
        )?;
        check_range(
            self.clearance_from_note_sp,
            0.20,
            4.00,
            "与音符的最小净空必须在 0.20 到 4.00 谱间之间",
        )?;
        check_range(
            self.clearance_from_dynamic_sp,
            0.20,
            4.00,
            "与力度记号的最小净空必须在 0.20 到 4.00 谱间之间",
        )?;
        check_range(
            self.clearance_from_lyric_sp,
            0.20,
            4.00,
            "与歌词的最小净空必须在 0.20 到 4.00 谱间之间",
        )?;
        check_range(
            self.system_break_left_overhang_sp,
            0.0,
            3.00,
            "跨行左侧延伸量必须在 0.00 到 3.00 谱间之间",
        )?;
        check_range(
            self.system_break_right_overhang_sp,
            0.0,
            3.00,
            "跨行右侧延伸量必须在 0.00 到 3.00 谱间之间",
        )?;
        check_range(
            self.half_pedal_depth_min,
            0.05,
            0.60,
            "半踏板深度下限必须在 0.05 到 0.60 之间",
        )?;
        check_range(
            self.half_pedal_depth_max,
            0.40,
            0.95,
            "半踏板深度上限必须在 0.40 到 0.95 之间",
        )?;
        if self.half_pedal_depth_min >= self.half_pedal_depth_max {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidSpecParameter,
                "半踏板深度下限必须小于深度上限",
            ));
        }
        check_range(
            self.quarter_pedal_threshold,
            self.half_pedal_depth_min,
            self.half_pedal_depth_max,
            "四分之一踏板阈值必须落在半踏板深度区间内",
        )?;
        check_range(
            self.half_pedal_step_lift_sp,
            0.10,
            2.00,
            "半踏板阶梯抬升量必须在 0.10 到 2.00 谱间之间",
        )?;
        check_range(
            self.dash_length_sp,
            0.15,
            2.50,
            "虚线实段长度必须在 0.15 到 2.50 谱间之间",
        )?;
        check_range(
            self.dash_gap_sp,
            0.10,
            2.00,
            "虚线间隔长度必须在 0.10 到 2.00 谱间之间",
        )?;
        check_range(
            self.max_vertical_shift_sp,
            1.00,
            16.00,
            "最大垂直避让偏移必须在 1.00 到 16.00 谱间之间",
        )?;
        Ok(())
    }

    pub fn clearance_for_obstacle(&self, kind: ObstacleKind) -> f64 {
        match kind {
            ObstacleKind::NoteheadOrLedger | ObstacleKind::Articulation => {
                self.clearance_from_note_sp
            }
            ObstacleKind::DynamicMark | ObstacleKind::FingerNumber => {
                self.clearance_from_dynamic_sp
            }
            ObstacleKind::LyricSyllable => self.clearance_from_lyric_sp,
            ObstacleKind::OtherLine => self.clearance_from_dynamic_sp * 0.85,
        }
    }
}

fn check_range(
    value: f64,
    min: f64,
    max: f64,
    message: &'static str,
) -> Result<(), PedalSpecError> {
    if !value.is_finite() || value < min || value > max {
        return Err(PedalSpecError::new(
            PedalDiagnosticCode::InvalidSpecParameter,
            message,
        ));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalControlEvent {
    pub id: u64,
    pub tick: u64,
    pub bar_index: u32,
    pub system_index: u32,
    pub x_sp: f64,
    pub kind: PedalEventKind,
    pub depth: f64,
    pub midi_cc64: u8,
    pub label_override: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObstacleBox {
    pub id: u64,
    pub system_index: u32,
    pub x_min_sp: f64,
    pub x_max_sp: f64,
    pub y_top_sp: f64,
    pub y_bottom_sp: f64,
    pub kind: ObstacleKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemGeometry {
    pub system_index: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub content_x_start_sp: f64,
    pub content_x_end_sp: f64,
    pub staff_bottom_y_sp: f64,
    pub obstacles: Vec<ObstacleBox>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RetakeNotchGeometry {
    pub center_x_sp: f64,
    pub base_y_sp: f64,
    pub apex_y_sp: f64,
    pub half_width_sp: f64,
    pub style: RetakeNotchStyle,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalSegment {
    pub span_id: u64,
    pub system_index: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub y_start_sp: f64,
    pub y_end_sp: f64,
    pub start_depth: f64,
    pub end_depth: f64,
    pub stroke: PedalLineStroke,
    pub is_half_pedal: bool,
    pub is_gradual: bool,
    pub has_left_ped_glyph: bool,
    pub parenthesized_ped: bool,
    pub left_hook: PedalHookDirection,
    pub right_hook: PedalHookDirection,
    pub left_retake_notch: Option<RetakeNotchGeometry>,
    pub right_retake_notch: Option<RetakeNotchGeometry>,
    pub dash_pattern_sp: Option<(f64, f64)>,
    pub label_text: String,
    pub closing_text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalSpanSummary {
    pub span_id: u64,
    pub start_event_id: u64,
    pub end_event_id: Option<u64>,
    pub start_tick: u64,
    pub end_tick: u64,
    pub peak_depth: f64,
    pub min_active_depth: f64,
    pub retake_count: usize,
    pub half_pedal_count: usize,
    pub system_breaks: usize,
    pub is_implicitly_closed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PedalDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: PedalDiagnosticCode,
    pub message: String,
    pub tick: Option<u64>,
    pub system_index: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalLayoutPlan {
    pub segments: Vec<PedalSegment>,
    pub spans: Vec<PedalSpanSummary>,
    pub system_baselines_sp: BTreeMap<u32, f64>,
    pub system_segment_counts: BTreeMap<u32, usize>,
    pub diagnostics: Vec<PedalDiagnostic>,
    pub total_retakes: usize,
    pub total_half_pedals: usize,
    pub total_system_splits: usize,
    pub max_collision_shift_sp: f64,
    pub style_label: String,
}

pub fn midi_cc64_to_depth(cc64: u8) -> f64 {
    f64::from(cc64.min(127)) / 127.0
}

pub fn depth_to_midi_cc64(depth: f64) -> Result<u8, PedalSpecError> {
    if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
        return Err(PedalSpecError::new(
            PedalDiagnosticCode::InvalidHalfPedalDepth,
            "踏板深度必须是 0.0 到 1.0 之间的有限数值",
        ));
    }
    Ok((depth * 127.0).round() as u8)
}

pub fn classify_cc64_kind(
    cc64: u8,
    spec: &PedalLineSpec,
) -> Result<PedalEventKind, PedalSpecError> {
    spec.validate()?;
    let depth = midi_cc64_to_depth(cc64);
    if depth < spec.half_pedal_depth_min {
        Ok(PedalEventKind::Release)
    } else if depth <= spec.quarter_pedal_threshold {
        Ok(PedalEventKind::QuarterPedal)
    } else if depth <= spec.half_pedal_depth_max {
        Ok(PedalEventKind::HalfPedal)
    } else {
        Ok(PedalEventKind::Depress)
    }
}

pub fn build_events_from_cc64(
    samples: &[(u64, u32, u32, f64, u8)],
    spec: &PedalLineSpec,
) -> Result<Vec<PedalControlEvent>, PedalSpecError> {
    spec.validate()?;
    let mut events = Vec::new();
    let mut prev_active = false;
    let mut prev_tick: Option<u64> = None;
    let mut next_id = 1u64;

    for &(tick, bar_index, system_index, x_sp, cc64) in samples {
        if !x_sp.is_finite() {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidSpecParameter,
                "控制采样横坐标必须是有限数值",
            ));
        }
        if let Some(pt) = prev_tick
            && tick < pt
        {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidEventOrder,
                "踏板控制采样时间戳必须按非递减顺序排列",
            ));
        }
        let depth = midi_cc64_to_depth(cc64);
        let mut kind = classify_cc64_kind(cc64, spec)?;
        if prev_active
            && matches!(kind, PedalEventKind::Depress)
            && let Some(pt) = prev_tick
            && tick.saturating_sub(pt) <= spec.min_retake_gap_ticks.saturating_mul(2)
        {
            kind = PedalEventKind::Retake;
        }
        prev_active = kind.is_active();
        prev_tick = Some(tick);
        events.push(PedalControlEvent {
            id: next_id,
            tick,
            bar_index,
            system_index,
            x_sp,
            kind,
            depth,
            midi_cc64: cc64,
            label_override: None,
        });
        next_id += 1;
    }

    Ok(events)
}

pub fn validate_pedal_events(
    events: &[PedalControlEvent],
    spec: &PedalLineSpec,
) -> Result<Vec<PedalDiagnostic>, PedalSpecError> {
    spec.validate()?;
    let mut diagnostics = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut prev_tick: Option<u64> = None;
    let mut prev_retake_tick: Option<u64> = None;
    let mut active = false;

    for ev in events {
        if !seen_ids.insert(ev.id) {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidEventOrder,
                format!("存在重复的踏板事件编号 {}", ev.id),
            ));
        }
        if !ev.x_sp.is_finite() {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidSpecParameter,
                format!("踏板事件 {} 的横坐标不是有限数值", ev.id),
            ));
        }
        if !ev.depth.is_finite() || !(0.0..=1.0).contains(&ev.depth) {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidHalfPedalDepth,
                format!("踏板事件 {} 的深度超出 0.0 到 1.0 范围", ev.id),
            ));
        }
        if let Some(pt) = prev_tick
            && ev.tick < pt
        {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidEventOrder,
                format!("踏板事件 {} 的时间戳早于前一事件", ev.id),
            ));
        }
        if matches!(ev.kind, PedalEventKind::Release) && !active {
            diagnostics.push(PedalDiagnostic {
                severity: DiagnosticSeverity::Warning,
                code: PedalDiagnosticCode::OrphanReleaseEvent,
                message: format!("发现孤立的抬踏板事件 {}", ev.id),
                tick: Some(ev.tick),
                system_index: Some(ev.system_index),
            });
        }
        if matches!(ev.kind, PedalEventKind::Retake) {
            if let Some(rt) = prev_retake_tick
                && ev.tick.saturating_sub(rt) < spec.min_retake_gap_ticks
            {
                diagnostics.push(PedalDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    code: PedalDiagnosticCode::RetakeTooClose,
                    message: format!("换踏板事件 {} 与前次换踏板间隔过短", ev.id),
                    tick: Some(ev.tick),
                    system_index: Some(ev.system_index),
                });
            }
            prev_retake_tick = Some(ev.tick);
        }
        if ev.kind.is_partial()
            && (ev.depth < spec.half_pedal_depth_min || ev.depth > spec.half_pedal_depth_max)
        {
            diagnostics.push(PedalDiagnostic {
                severity: DiagnosticSeverity::Info,
                code: PedalDiagnosticCode::DepthLevelClamped,
                message: format!("半踏板事件 {} 深度将被钳位至规范区间", ev.id),
                tick: Some(ev.tick),
                system_index: Some(ev.system_index),
            });
        }
        active = ev.kind.is_active();
        prev_tick = Some(ev.tick);
    }

    if active {
        diagnostics.push(PedalDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: PedalDiagnosticCode::UnclosedPedalSpan,
            message: "乐谱末尾仍存在未显式松开的延音踏板段落".to_string(),
            tick: prev_tick,
            system_index: events.last().map(|e| e.system_index),
        });
    }

    Ok(diagnostics)
}

#[derive(Debug, Clone)]
struct SpanBuilder {
    span_id: u64,
    start_event_id: u64,
    end_event_id: Option<u64>,
    start_tick: u64,
    end_tick: u64,
    events: Vec<PedalControlEvent>,
    peak_depth: f64,
    min_active_depth: f64,
    retake_count: usize,
    half_pedal_count: usize,
    is_implicitly_closed: bool,
}

fn format_half_pedal_label(
    kind: PedalEventKind,
    spec: &PedalLineSpec,
    override_label: &Option<String>,
) -> String {
    if let Some(custom) = override_label {
        return custom.clone();
    }
    match kind {
        PedalEventKind::HalfPedal => match spec.half_pedal_style {
            HalfPedalMarkStyle::TextFracHalf => "1/2 Ped.".to_string(),
            HalfPedalMarkStyle::UnicodeHalfGlyph => "½".to_string(),
            HalfPedalMarkStyle::DashedLineSegment | HalfPedalMarkStyle::VerticalDepthBracket => {
                "½".to_string()
            }
        },
        PedalEventKind::QuarterPedal => "1/4".to_string(),
        PedalEventKind::Depress | PedalEventKind::GradualDepress => {
            spec.notation_style.opening_glyph().to_string()
        }
        PedalEventKind::Continuation => {
            if spec.show_parenthesized_ped_on_break
                && !spec.notation_style.opening_glyph().is_empty()
            {
                format!("({})", spec.notation_style.opening_glyph())
            } else {
                String::new()
            }
        }
        PedalEventKind::Retake | PedalEventKind::GradualRelease | PedalEventKind::Release => {
            String::new()
        }
    }
}

fn effective_depth_for_event(ev: &PedalControlEvent, spec: &PedalLineSpec) -> f64 {
    if ev.kind.is_partial() {
        ev.depth
            .clamp(spec.half_pedal_depth_min, spec.half_pedal_depth_max)
    } else if matches!(ev.kind, PedalEventKind::Release) {
        0.0
    } else {
        ev.depth.clamp(0.0, 1.0)
    }
}

fn depth_vertical_offset(depth: f64, spec: &PedalLineSpec) -> f64 {
    match spec.half_pedal_style {
        HalfPedalMarkStyle::VerticalDepthBracket => {
            let clamped = depth.clamp(0.0, 1.0);
            (1.0 - clamped) * spec.half_pedal_step_lift_sp * 2.0
        }
        HalfPedalMarkStyle::TextFracHalf
        | HalfPedalMarkStyle::UnicodeHalfGlyph
        | HalfPedalMarkStyle::DashedLineSegment => 0.0,
    }
}

fn stroke_for_segment(
    is_half: bool,
    is_gradual: bool,
    spec: &PedalLineSpec,
) -> (PedalLineStroke, Option<(f64, f64)>) {
    if is_half && matches!(spec.half_pedal_style, HalfPedalMarkStyle::DashedLineSegment) {
        return (
            PedalLineStroke::Dashed,
            Some((spec.dash_length_sp, spec.dash_gap_sp)),
        );
    }
    if is_gradual {
        return (
            PedalLineStroke::Dotted,
            Some((spec.line_thickness_sp * 2.0, spec.dash_gap_sp * 0.75)),
        );
    }
    (PedalLineStroke::Solid, None)
}

fn build_retake_notch(center_x: f64, base_y: f64, spec: &PedalLineSpec) -> RetakeNotchGeometry {
    let apex_y = match spec.retake_style {
        RetakeNotchStyle::InvertedV | RetakeNotchStyle::SteppedHook => {
            base_y - spec.retake_notch_height_sp
        }
        RetakeNotchStyle::GapSplit => base_y,
    };
    RetakeNotchGeometry {
        center_x_sp: center_x,
        base_y_sp: base_y,
        apex_y_sp: apex_y,
        half_width_sp: spec.retake_notch_width_sp * 0.5,
        style: spec.retake_style,
    }
}

fn validate_systems(
    systems: &[SystemGeometry],
) -> Result<BTreeMap<u32, &SystemGeometry>, PedalSpecError> {
    let mut map = BTreeMap::new();
    for sys in systems {
        if !sys.content_x_start_sp.is_finite()
            || !sys.content_x_end_sp.is_finite()
            || sys.content_x_end_sp <= sys.content_x_start_sp
        {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidSpecParameter,
                format!("谱行 {} 的横向版心范围无效", sys.system_index),
            ));
        }
        if !sys.staff_bottom_y_sp.is_finite() {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidSpecParameter,
                format!("谱行 {} 的下谱线基准纵坐标无效", sys.system_index),
            ));
        }
        if sys.end_tick <= sys.start_tick {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidSpecParameter,
                format!("谱行 {} 的时间刻度范围无效", sys.system_index),
            ));
        }
        if map.insert(sys.system_index, sys).is_some() {
            return Err(PedalSpecError::new(
                PedalDiagnosticCode::InvalidSpecParameter,
                format!("存在重复的谱行编号 {}", sys.system_index),
            ));
        }
    }
    Ok(map)
}

fn group_events_into_spans(
    events: &[PedalControlEvent],
    systems_by_id: &BTreeMap<u32, &SystemGeometry>,
    spec: &PedalLineSpec,
) -> Vec<SpanBuilder> {
    let mut spans = Vec::new();
    let mut current: Option<SpanBuilder> = None;
    let mut next_span_id = 1u64;

    for ev in events {
        match ev.kind {
            PedalEventKind::Release => {
                if let Some(mut builder) = current.take() {
                    builder.end_event_id = Some(ev.id);
                    builder.end_tick = ev.tick;
                    builder.events.push(ev.clone());
                    spans.push(builder);
                }
            }
            PedalEventKind::Depress
            | PedalEventKind::HalfPedal
            | PedalEventKind::QuarterPedal
            | PedalEventKind::GradualDepress
            | PedalEventKind::Continuation => {
                let eff_depth = effective_depth_for_event(ev, spec);
                if let Some(builder) = current.as_mut() {
                    builder.end_tick = ev.tick;
                    builder.peak_depth = builder.peak_depth.max(eff_depth);
                    builder.min_active_depth = builder.min_active_depth.min(eff_depth);
                    if ev.kind.is_partial() {
                        builder.half_pedal_count += 1;
                    }
                    builder.events.push(ev.clone());
                } else {
                    current = Some(SpanBuilder {
                        span_id: next_span_id,
                        start_event_id: ev.id,
                        end_event_id: None,
                        start_tick: ev.tick,
                        end_tick: ev.tick,
                        events: vec![ev.clone()],
                        peak_depth: eff_depth,
                        min_active_depth: eff_depth,
                        retake_count: 0,
                        half_pedal_count: usize::from(ev.kind.is_partial()),
                        is_implicitly_closed: false,
                    });
                    next_span_id += 1;
                }
            }
            PedalEventKind::Retake => {
                let eff_depth = effective_depth_for_event(ev, spec);
                if let Some(builder) = current.as_mut() {
                    builder.end_tick = ev.tick;
                    builder.retake_count += 1;
                    builder.peak_depth = builder.peak_depth.max(eff_depth);
                    builder.min_active_depth = builder.min_active_depth.min(eff_depth);
                    builder.events.push(ev.clone());
                } else {
                    current = Some(SpanBuilder {
                        span_id: next_span_id,
                        start_event_id: ev.id,
                        end_event_id: None,
                        start_tick: ev.tick,
                        end_tick: ev.tick,
                        events: vec![ev.clone()],
                        peak_depth: eff_depth,
                        min_active_depth: eff_depth,
                        retake_count: 1,
                        half_pedal_count: 0,
                        is_implicitly_closed: false,
                    });
                    next_span_id += 1;
                }
            }
            PedalEventKind::GradualRelease => {
                if let Some(builder) = current.as_mut() {
                    builder.end_tick = ev.tick;
                    builder.events.push(ev.clone());
                }
            }
        }
    }

    if let Some(mut builder) = current {
        if spec.allow_implicit_end_at_barline
            && let Some(last_ev) = builder.events.last()
            && let Some(sys) = systems_by_id.get(&last_ev.system_index)
        {
            builder.end_tick = builder.end_tick.max(sys.end_tick);
            builder.is_implicitly_closed = true;
        }
        spans.push(builder);
    }

    spans
}

pub fn compute_segment_bounds(seg: &PedalSegment, spec: &PedalLineSpec) -> (f64, f64, f64, f64) {
    let x_min = seg.x_start_sp.min(seg.x_end_sp);
    let x_max = seg.x_start_sp.max(seg.x_end_sp);
    let mut y_top = seg.y_start_sp.min(seg.y_end_sp) - spec.line_thickness_sp * 0.5;
    let mut y_bottom = seg.y_start_sp.max(seg.y_end_sp) + spec.line_thickness_sp * 0.5;

    if matches!(seg.left_hook, PedalHookDirection::Up)
        || matches!(seg.right_hook, PedalHookDirection::Up)
    {
        y_top = y_top.min(seg.y_start_sp.min(seg.y_end_sp) - spec.hook_height_sp);
    }
    if matches!(seg.left_hook, PedalHookDirection::Down)
        || matches!(seg.right_hook, PedalHookDirection::Down)
    {
        y_bottom = y_bottom.max(seg.y_start_sp.max(seg.y_end_sp) + spec.hook_height_sp);
    }
    if let Some(notch) = &seg.left_retake_notch {
        y_top = y_top.min(notch.apex_y_sp);
    }
    if let Some(notch) = &seg.right_retake_notch {
        y_top = y_top.min(notch.apex_y_sp);
    }
    (x_min, x_max, y_top, y_bottom)
}

pub fn has_obstacle_overlap(
    seg: &PedalSegment,
    obstacle: &ObstacleBox,
    spec: &PedalLineSpec,
) -> bool {
    if seg.system_index != obstacle.system_index {
        return false;
    }
    let (x_min, x_max, y_top, y_bottom) = compute_segment_bounds(seg, spec);
    let clearance = spec.clearance_for_obstacle(obstacle.kind);
    let x_overlap = x_max >= obstacle.x_min_sp && x_min <= obstacle.x_max_sp;
    let y_overlap =
        y_top + 1e-9 < obstacle.y_bottom_sp + clearance && y_bottom > obstacle.y_top_sp + 1e-9;
    x_overlap && y_overlap
}

fn collision_diagnostic_code(kind: ObstacleKind) -> PedalDiagnosticCode {
    match kind {
        ObstacleKind::NoteheadOrLedger | ObstacleKind::Articulation => {
            PedalDiagnosticCode::CollisionWithNoteheadOrBeam
        }
        ObstacleKind::DynamicMark | ObstacleKind::FingerNumber => {
            PedalDiagnosticCode::CollisionWithDynamic
        }
        ObstacleKind::LyricSyllable => PedalDiagnosticCode::CollisionWithLyric,
        ObstacleKind::OtherLine => PedalDiagnosticCode::InsufficientVerticalClearance,
    }
}

pub fn layout_piano_pedal_lines(
    spec: &PedalLineSpec,
    events: &[PedalControlEvent],
    systems: &[SystemGeometry],
) -> Result<PedalLayoutPlan, PedalSpecError> {
    spec.validate()?;
    let systems_by_id = validate_systems(systems)?;
    let mut diagnostics = validate_pedal_events(events, spec)?;
    let span_builders = group_events_into_spans(events, &systems_by_id, spec);

    let mut segments = Vec::new();
    let mut summaries = Vec::new();
    let mut total_retakes = 0usize;
    let mut total_half_pedals = 0usize;
    let mut total_system_splits = 0usize;

    for builder in &span_builders {
        let mut system_breaks = 0usize;
        let count = builder.events.len();

        for idx in 0..count {
            let cur = &builder.events[idx];
            if matches!(cur.kind, PedalEventKind::Release) {
                continue;
            }
            let Some(cur_sys) = systems_by_id.get(&cur.system_index) else {
                return Err(PedalSpecError::new(
                    PedalDiagnosticCode::InvalidSpecParameter,
                    format!(
                        "踏板事件 {} 引用了不存在的谱行 {}",
                        cur.id, cur.system_index
                    ),
                ));
            };
            let base_y = cur_sys.staff_bottom_y_sp + spec.base_offset_below_staff_sp;
            let cur_depth = effective_depth_for_event(cur, spec);
            let is_half = cur.kind.is_partial();
            let is_gradual = matches!(
                cur.kind,
                PedalEventKind::GradualRelease | PedalEventKind::GradualDepress
            );
            let next_opt = builder.events.get(idx + 1);

            match next_opt {
                Some(next) if next.system_index == cur.system_index => {
                    let next_depth = effective_depth_for_event(next, spec);
                    let x_start = cur.x_sp;
                    let x_end = next.x_sp;
                    let y_start = base_y - depth_vertical_offset(cur_depth, spec);
                    let y_end = base_y - depth_vertical_offset(next_depth, spec);
                    let is_seg_gradual =
                        is_gradual || matches!(next.kind, PedalEventKind::GradualRelease);
                    let (stroke, dash_pattern_sp) =
                        stroke_for_segment(is_half, is_seg_gradual, spec);
                    let has_left_glyph =
                        idx == 0 || is_half || matches!(cur.kind, PedalEventKind::Continuation);
                    let right_hook = if matches!(next.kind, PedalEventKind::Release)
                        && !matches!(spec.notation_style, PedalNotationStyle::PedAndAsterisk)
                    {
                        spec.hook_direction
                    } else {
                        PedalHookDirection::None
                    };
                    let left_hook = if idx == 0
                        && matches!(spec.notation_style, PedalNotationStyle::BracketOnly)
                    {
                        spec.hook_direction
                    } else {
                        PedalHookDirection::None
                    };
                    let left_retake_notch = if matches!(cur.kind, PedalEventKind::Retake) {
                        Some(build_retake_notch(x_start, y_start, spec))
                    } else {
                        None
                    };
                    let right_retake_notch = if matches!(next.kind, PedalEventKind::Retake) {
                        Some(build_retake_notch(x_end, y_end, spec))
                    } else {
                        None
                    };
                    let closing_text = if matches!(next.kind, PedalEventKind::Release) {
                        spec.notation_style.closing_glyph().to_string()
                    } else {
                        String::new()
                    };
                    if (x_end - x_start).abs() < spec.min_span_width_sp {
                        diagnostics.push(PedalDiagnostic {
                            severity: DiagnosticSeverity::Warning,
                            code: PedalDiagnosticCode::SpanBelowMinimumWidth,
                            message: format!(
                                "延音段 {} 在谱行 {} 上的水平跨度小于最小排版宽度",
                                builder.span_id, cur.system_index
                            ),
                            tick: Some(cur.tick),
                            system_index: Some(cur.system_index),
                        });
                    }
                    segments.push(PedalSegment {
                        span_id: builder.span_id,
                        system_index: cur.system_index,
                        start_tick: cur.tick,
                        end_tick: next.tick,
                        x_start_sp: x_start,
                        x_end_sp: x_end,
                        y_start_sp: y_start,
                        y_end_sp: y_end,
                        start_depth: cur_depth,
                        end_depth: next_depth,
                        stroke,
                        is_half_pedal: is_half,
                        is_gradual: is_seg_gradual,
                        has_left_ped_glyph: has_left_glyph,
                        parenthesized_ped: matches!(cur.kind, PedalEventKind::Continuation)
                            && spec.show_parenthesized_ped_on_break,
                        left_hook,
                        right_hook,
                        left_retake_notch,
                        right_retake_notch,
                        dash_pattern_sp,
                        label_text: format_half_pedal_label(cur.kind, spec, &cur.label_override),
                        closing_text,
                    });
                }
                Some(next) => {
                    let x_start = cur.x_sp;
                    let x_end = cur_sys.content_x_end_sp + spec.system_break_right_overhang_sp;
                    let y_start = base_y - depth_vertical_offset(cur_depth, spec);
                    let (stroke, dash_pattern_sp) = stroke_for_segment(is_half, is_gradual, spec);
                    segments.push(PedalSegment {
                        span_id: builder.span_id,
                        system_index: cur.system_index,
                        start_tick: cur.tick,
                        end_tick: cur_sys.end_tick,
                        x_start_sp: x_start,
                        x_end_sp: x_end,
                        y_start_sp: y_start,
                        y_end_sp: y_start,
                        start_depth: cur_depth,
                        end_depth: cur_depth,
                        stroke,
                        is_half_pedal: is_half,
                        is_gradual,
                        has_left_ped_glyph: idx == 0 || is_half,
                        parenthesized_ped: false,
                        left_hook: PedalHookDirection::None,
                        right_hook: PedalHookDirection::None,
                        left_retake_notch: if matches!(cur.kind, PedalEventKind::Retake) {
                            Some(build_retake_notch(x_start, y_start, spec))
                        } else {
                            None
                        },
                        right_retake_notch: None,
                        dash_pattern_sp,
                        label_text: format_half_pedal_label(cur.kind, spec, &cur.label_override),
                        closing_text: String::new(),
                    });

                    for (&sys_idx, mid_sys) in &systems_by_id {
                        if sys_idx > cur.system_index && sys_idx < next.system_index {
                            system_breaks += 1;
                            total_system_splits += 1;
                            let mid_y = mid_sys.staff_bottom_y_sp + spec.base_offset_below_staff_sp
                                - depth_vertical_offset(cur_depth, spec);
                            segments.push(PedalSegment {
                                span_id: builder.span_id,
                                system_index: sys_idx,
                                start_tick: mid_sys.start_tick,
                                end_tick: mid_sys.end_tick,
                                x_start_sp: (mid_sys.content_x_start_sp
                                    - spec.system_break_left_overhang_sp)
                                    .max(0.0),
                                x_end_sp: mid_sys.content_x_end_sp
                                    + spec.system_break_right_overhang_sp,
                                y_start_sp: mid_y,
                                y_end_sp: mid_y,
                                start_depth: cur_depth,
                                end_depth: cur_depth,
                                stroke,
                                is_half_pedal: is_half,
                                is_gradual: false,
                                has_left_ped_glyph: spec.show_parenthesized_ped_on_break,
                                parenthesized_ped: spec.show_parenthesized_ped_on_break,
                                left_hook: PedalHookDirection::None,
                                right_hook: PedalHookDirection::None,
                                left_retake_notch: None,
                                right_retake_notch: None,
                                dash_pattern_sp,
                                label_text: format_half_pedal_label(
                                    PedalEventKind::Continuation,
                                    spec,
                                    &None,
                                ),
                                closing_text: String::new(),
                            });
                        }
                    }

                    if let Some(next_sys) = systems_by_id.get(&next.system_index) {
                        system_breaks += 1;
                        total_system_splits += 1;
                        let next_depth = effective_depth_for_event(next, spec);
                        let cont_x_start = (next_sys.content_x_start_sp
                            - spec.system_break_left_overhang_sp)
                            .max(0.0);
                        let cont_y = next_sys.staff_bottom_y_sp + spec.base_offset_below_staff_sp
                            - depth_vertical_offset(cur_depth, spec);
                        let cont_y_end = next_sys.staff_bottom_y_sp
                            + spec.base_offset_below_staff_sp
                            - depth_vertical_offset(next_depth, spec);
                        let right_hook = if matches!(next.kind, PedalEventKind::Release)
                            && !matches!(spec.notation_style, PedalNotationStyle::PedAndAsterisk)
                        {
                            spec.hook_direction
                        } else {
                            PedalHookDirection::None
                        };
                        let closing_text = if matches!(next.kind, PedalEventKind::Release) {
                            spec.notation_style.closing_glyph().to_string()
                        } else {
                            String::new()
                        };
                        segments.push(PedalSegment {
                            span_id: builder.span_id,
                            system_index: next.system_index,
                            start_tick: next_sys.start_tick,
                            end_tick: next.tick,
                            x_start_sp: cont_x_start,
                            x_end_sp: next.x_sp,
                            y_start_sp: cont_y,
                            y_end_sp: cont_y_end,
                            start_depth: cur_depth,
                            end_depth: next_depth,
                            stroke,
                            is_half_pedal: is_half,
                            is_gradual: is_gradual
                                || matches!(next.kind, PedalEventKind::GradualRelease),
                            has_left_ped_glyph: spec.show_parenthesized_ped_on_break,
                            parenthesized_ped: spec.show_parenthesized_ped_on_break,
                            left_hook: PedalHookDirection::None,
                            right_hook,
                            left_retake_notch: None,
                            right_retake_notch: if matches!(next.kind, PedalEventKind::Retake) {
                                Some(build_retake_notch(next.x_sp, cont_y_end, spec))
                            } else {
                                None
                            },
                            dash_pattern_sp,
                            label_text: format_half_pedal_label(
                                PedalEventKind::Continuation,
                                spec,
                                &None,
                            ),
                            closing_text,
                        });
                        diagnostics.push(PedalDiagnostic {
                            severity: DiagnosticSeverity::Info,
                            code: PedalDiagnosticCode::SystemBreakSplitApplied,
                            message: format!(
                                "延音段 {} 已在谱行 {} 与 {} 之间执行跨行拆分",
                                builder.span_id, cur.system_index, next.system_index
                            ),
                            tick: Some(next_sys.start_tick),
                            system_index: Some(next.system_index),
                        });
                    }
                }
                None => {
                    if builder.is_implicitly_closed {
                        let x_start = cur.x_sp;
                        let x_end = cur_sys.content_x_end_sp;
                        let y_start = base_y - depth_vertical_offset(cur_depth, spec);
                        let (stroke, dash_pattern_sp) =
                            stroke_for_segment(is_half, is_gradual, spec);
                        segments.push(PedalSegment {
                            span_id: builder.span_id,
                            system_index: cur.system_index,
                            start_tick: cur.tick,
                            end_tick: builder.end_tick,
                            x_start_sp: x_start,
                            x_end_sp: x_end,
                            y_start_sp: y_start,
                            y_end_sp: y_start,
                            start_depth: cur_depth,
                            end_depth: cur_depth,
                            stroke,
                            is_half_pedal: is_half,
                            is_gradual,
                            has_left_ped_glyph: idx == 0 || is_half,
                            parenthesized_ped: false,
                            left_hook: PedalHookDirection::None,
                            right_hook: PedalHookDirection::None,
                            left_retake_notch: if matches!(cur.kind, PedalEventKind::Retake) {
                                Some(build_retake_notch(x_start, y_start, spec))
                            } else {
                                None
                            },
                            right_retake_notch: None,
                            dash_pattern_sp,
                            label_text: format_half_pedal_label(
                                cur.kind,
                                spec,
                                &cur.label_override,
                            ),
                            closing_text: String::new(),
                        });
                    }
                }
            }
        }

        total_retakes += builder.retake_count;
        total_half_pedals += builder.half_pedal_count;
        summaries.push(PedalSpanSummary {
            span_id: builder.span_id,
            start_event_id: builder.start_event_id,
            end_event_id: builder.end_event_id,
            start_tick: builder.start_tick,
            end_tick: builder.end_tick,
            peak_depth: builder.peak_depth,
            min_active_depth: builder.min_active_depth,
            retake_count: builder.retake_count,
            half_pedal_count: builder.half_pedal_count,
            system_breaks,
            is_implicitly_closed: builder.is_implicitly_closed,
        });
    }

    let mut max_collision_shift_sp = 0.0f64;
    let mut system_baselines_sp = BTreeMap::new();
    let mut system_shifts = BTreeMap::new();

    for sys in systems {
        let base_y = sys.staff_bottom_y_sp + spec.base_offset_below_staff_sp;
        let mut required_shift = 0.0f64;
        for seg in segments
            .iter_mut()
            .filter(|s| s.system_index == sys.system_index)
        {
            let mut seg_shift = 0.0f64;
            for obs in &sys.obstacles {
                if obs.system_index != sys.system_index {
                    continue;
                }
                if has_obstacle_overlap(seg, obs, spec) {
                    let (_, _, y_top, _) = compute_segment_bounds(seg, spec);
                    let clearance = spec.clearance_for_obstacle(obs.kind);
                    let needed = (obs.y_bottom_sp + clearance) - y_top;
                    if needed > seg_shift {
                        seg_shift = needed;
                        diagnostics.push(PedalDiagnostic {
                            severity: DiagnosticSeverity::Info,
                            code: collision_diagnostic_code(obs.kind),
                            message: format!(
                                "谱行 {} 延音段 {} 已避让障碍物 {}",
                                sys.system_index, seg.span_id, obs.id
                            ),
                            tick: Some(seg.start_tick),
                            system_index: Some(sys.system_index),
                        });
                    }
                }
            }
            let clamped = seg_shift.clamp(0.0, spec.max_vertical_shift_sp);
            if !spec.align_across_system && clamped > 0.0 {
                shift_segment_y(seg, clamped);
                max_collision_shift_sp = max_collision_shift_sp.max(clamped);
            }
            if clamped > required_shift {
                required_shift = clamped;
            }
        }
        system_shifts.insert(sys.system_index, required_shift);
        system_baselines_sp.insert(sys.system_index, base_y + required_shift);
    }

    if spec.align_across_system {
        for seg in &mut segments {
            let shift = system_shifts.get(&seg.system_index).copied().unwrap_or(0.0);
            if shift > 0.0 {
                shift_segment_y(seg, shift);
                max_collision_shift_sp = max_collision_shift_sp.max(shift);
            }
        }
    }

    let mut system_segment_counts = BTreeMap::new();
    for seg in &segments {
        *system_segment_counts.entry(seg.system_index).or_insert(0) += 1;
    }

    Ok(PedalLayoutPlan {
        segments,
        spans: summaries,
        system_baselines_sp,
        system_segment_counts,
        diagnostics,
        total_retakes,
        total_half_pedals,
        total_system_splits,
        max_collision_shift_sp,
        style_label: spec.notation_style.display_name().to_string(),
    })
}

fn shift_segment_y(seg: &mut PedalSegment, delta_y: f64) {
    seg.y_start_sp += delta_y;
    seg.y_end_sp += delta_y;
    if let Some(notch) = seg.left_retake_notch.as_mut() {
        notch.base_y_sp += delta_y;
        notch.apex_y_sp += delta_y;
    }
    if let Some(notch) = seg.right_retake_notch.as_mut() {
        notch.base_y_sp += delta_y;
        notch.apex_y_sp += delta_y;
    }
}

pub fn export_pedal_plan_summary_zh(plan: &PedalLayoutPlan) -> String {
    format!(
        "延音踏板排版风格：{}；段落数：{}；线条分段数：{}；半踏板数：{}；换踏板数：{}；跨行拆分数：{}；最大避让偏移：{:.2} 谱间；诊断数：{}",
        plan.style_label,
        plan.spans.len(),
        plan.segments.len(),
        plan.total_half_pedals,
        plan.total_retakes,
        plan.total_system_splits,
        plan.max_collision_shift_sp,
        plan.diagnostics.len()
    )
}

#[cfg(test)]
mod tests;
