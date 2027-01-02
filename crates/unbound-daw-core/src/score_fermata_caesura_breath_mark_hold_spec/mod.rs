use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_STAFF_BOTTOM_SP: f64 = 0.0;
const DEFAULT_STAFF_TOP_SP: f64 = 4.0;
const DEFAULT_FERMATA_CLEARANCE_SP: f64 = 0.55;
const DEFAULT_COLLISION_STEP_SP: f64 = 0.35;
const MAX_COLLISION_ITERATIONS: usize = 32;
const DEFAULT_MIN_BREATH_REMAINING_TICKS: u64 = 30;
const DEFAULT_MAX_BREATH_SHORTEN_PERCENT: f64 = 50.0;
const DEFAULT_CAESURA_WIDTH_SP: f64 = 1.15;
const DEFAULT_CAESURA_HEIGHT_SP: f64 = 1.60;
const DEFAULT_BREATH_WIDTH_SP: f64 = 0.55;
const DEFAULT_BREATH_HEIGHT_SP: f64 = 0.85;
const EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum HoldSpecError {
    InvalidStaffBounds {
        bottom_sp: f64,
        top_sp: f64,
    },
    InvalidClearance {
        clearance_sp: f64,
    },
    InvalidTiming {
        ppq: u32,
        tempo_bpm: f64,
    },
    InvalidDurationTicks {
        event_id: u64,
        duration_ticks: u64,
    },
    InvalidStretchMultiplier {
        mark_id: u64,
        multiplier: f64,
    },
    InvalidPauseDuration {
        mark_id: u64,
        pause_ms: f64,
    },
    InvalidShortenPercent {
        mark_id: u64,
        shorten_percent: f64,
        max_percent: f64,
    },
    InvalidMinRemainingTicks {
        mark_id: u64,
        min_remaining_ticks: u64,
        original_duration_ticks: u64,
    },
    EmptyStaffSet,
    DuplicateMarkId {
        kind: String,
        mark_id: u64,
    },
    DuplicateEventId {
        event_id: u64,
    },
    AnchorEventNotFound {
        mark_id: u64,
        event_id: u64,
    },
    PrecedingNoteNotFound {
        mark_id: u64,
        note_id: u64,
    },
    NonFiniteCoordinate {
        label: String,
        value: f64,
    },
}

impl fmt::Display for HoldSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStaffBounds { bottom_sp, top_sp } => {
                write!(
                    f,
                    "谱表垂直边界无效：下沿 {bottom_sp:.3} 必须小于上沿 {top_sp:.3} 且均为有限数值"
                )
            }
            Self::InvalidClearance { clearance_sp } => {
                write!(f, "防碰撞间距无效：{clearance_sp:.3} 必须为非负有限数值")
            }
            Self::InvalidTiming { ppq, tempo_bpm } => {
                write!(
                    f,
                    "时间基准无效：每四分音符刻度 {ppq} 必须大于 0，速度 {tempo_bpm:.3} BPM 必须为正有限数值"
                )
            }
            Self::InvalidDurationTicks {
                event_id,
                duration_ticks,
            } => {
                write!(
                    f,
                    "事件 {event_id} 时值无效：duration_ticks={duration_ticks} 必须大于 0"
                )
            }
            Self::InvalidStretchMultiplier {
                mark_id,
                multiplier,
            } => {
                write!(
                    f,
                    "延长记号 {mark_id} 拉伸倍率无效：{multiplier:.3} 必须大于或等于 1.0 且为有限数值"
                )
            }
            Self::InvalidPauseDuration { mark_id, pause_ms } => {
                write!(
                    f,
                    "休止顿号 {mark_id} 停顿时长无效：{pause_ms:.3} 毫秒必须为非负有限数值"
                )
            }
            Self::InvalidShortenPercent {
                mark_id,
                shorten_percent,
                max_percent,
            } => {
                write!(
                    f,
                    "换气记号 {mark_id} 缩短百分比无效：{shorten_percent:.3}% 必须位于 (0, {max_percent:.3}]"
                )
            }
            Self::InvalidMinRemainingTicks {
                mark_id,
                min_remaining_ticks,
                original_duration_ticks,
            } => {
                write!(
                    f,
                    "换气记号 {mark_id} 最短保留时值无效：{min_remaining_ticks} 超过或等于原时值 {original_duration_ticks}"
                )
            }
            Self::EmptyStaffSet => write!(f, "乐队谱表集合不能为空"),
            Self::DuplicateMarkId { kind, mark_id } => {
                write!(f, "{kind}存在重复标识：{mark_id}")
            }
            Self::DuplicateEventId { event_id } => {
                write!(f, "事件集合存在重复标识：{event_id}")
            }
            Self::AnchorEventNotFound { mark_id, event_id } => {
                write!(f, "延长记号 {mark_id} 引用的锚定事件 {event_id} 不存在")
            }
            Self::PrecedingNoteNotFound { mark_id, note_id } => {
                write!(f, "换气记号 {mark_id} 引用的前驱音符 {note_id} 不存在")
            }
            Self::NonFiniteCoordinate { label, value } => {
                write!(f, "坐标字段「{label}」不是有限数值：{value}")
            }
        }
    }
}

impl std::error::Error for HoldSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FermataStyle {
    Normal,
    ShortTriangular,
    LongRectangular,
    VeryLong,
}

impl FermataStyle {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Normal => "常规圆弧延长记号",
            Self::ShortTriangular => "短三角延长记号",
            Self::LongRectangular => "长方形延长记号",
            Self::VeryLong => "极长双框延长记号",
        }
    }

    pub fn default_multiplier(self) -> f64 {
        match self {
            Self::Normal => 1.75,
            Self::ShortTriangular => 1.35,
            Self::LongRectangular => 2.25,
            Self::VeryLong => 3.00,
        }
    }

    pub fn default_min_extra_ms(self) -> f64 {
        match self {
            Self::Normal => 220.0,
            Self::ShortTriangular => 110.0,
            Self::LongRectangular => 420.0,
            Self::VeryLong => 720.0,
        }
    }

    pub fn glyph_size_sp(self) -> (f64, f64) {
        match self {
            Self::Normal => (1.85, 1.05),
            Self::ShortTriangular => (1.65, 1.15),
            Self::LongRectangular => (2.05, 1.10),
            Self::VeryLong => (2.45, 1.25),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FermataPlacement {
    Above,
    Below,
}

impl FermataPlacement {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Above => "谱表上方",
            Self::Below => "谱表下方",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorTargetKind {
    Note,
    Rest,
    Barline,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HoldAnchor {
    Note {
        event_id: u64,
        center_x_sp: f64,
        note_bottom_sp: f64,
        note_top_sp: f64,
        stem_tip_sp: Option<f64>,
    },
    Rest {
        event_id: u64,
        center_x_sp: f64,
        rest_bottom_sp: f64,
        rest_top_sp: f64,
    },
    Barline {
        bar_index: u32,
        center_x_sp: f64,
        is_double_bar: bool,
    },
}

impl HoldAnchor {
    pub fn kind(&self) -> AnchorTargetKind {
        match self {
            Self::Note { .. } => AnchorTargetKind::Note,
            Self::Rest { .. } => AnchorTargetKind::Rest,
            Self::Barline { .. } => AnchorTargetKind::Barline,
        }
    }

    pub fn center_x_sp(&self) -> f64 {
        match self {
            Self::Note { center_x_sp, .. }
            | Self::Rest { center_x_sp, .. }
            | Self::Barline { center_x_sp, .. } => *center_x_sp,
        }
    }

    pub fn event_id(&self) -> Option<u64> {
        match self {
            Self::Note { event_id, .. } | Self::Rest { event_id, .. } => Some(*event_id),
            Self::Barline { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutRectSp {
    pub left_sp: f64,
    pub right_sp: f64,
    pub bottom_sp: f64,
    pub top_sp: f64,
}

impl LayoutRectSp {
    pub fn intersects(self, other: Self, padding_sp: f64) -> bool {
        let horizontal_overlap = self.left_sp < other.right_sp + padding_sp
            && self.right_sp + padding_sp > other.left_sp;
        let vertical_overlap = self.bottom_sp < other.top_sp + padding_sp
            && self.top_sp + padding_sp > other.bottom_sp;
        horizontal_overlap && vertical_overlap
    }

    pub fn shifted_y(self, delta_sp: f64) -> Self {
        Self {
            left_sp: self.left_sp,
            right_sp: self.right_sp,
            bottom_sp: self.bottom_sp + delta_sp,
            top_sp: self.top_sp + delta_sp,
        }
    }

    pub fn is_finite(self) -> bool {
        self.left_sp.is_finite()
            && self.right_sp.is_finite()
            && self.bottom_sp.is_finite()
            && self.top_sp.is_finite()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaffGeometryConfig {
    pub staff_bottom_sp: f64,
    pub staff_top_sp: f64,
    pub clearance_sp: f64,
    pub collision_step_sp: f64,
}

impl Default for StaffGeometryConfig {
    fn default() -> Self {
        Self {
            staff_bottom_sp: DEFAULT_STAFF_BOTTOM_SP,
            staff_top_sp: DEFAULT_STAFF_TOP_SP,
            clearance_sp: DEFAULT_FERMATA_CLEARANCE_SP,
            collision_step_sp: DEFAULT_COLLISION_STEP_SP,
        }
    }
}

impl StaffGeometryConfig {
    pub fn validate(&self) -> Result<(), HoldSpecError> {
        if !self.staff_bottom_sp.is_finite()
            || !self.staff_top_sp.is_finite()
            || self.staff_bottom_sp >= self.staff_top_sp
        {
            return Err(HoldSpecError::InvalidStaffBounds {
                bottom_sp: self.staff_bottom_sp,
                top_sp: self.staff_top_sp,
            });
        }
        if !self.clearance_sp.is_finite() || self.clearance_sp < 0.0 {
            return Err(HoldSpecError::InvalidClearance {
                clearance_sp: self.clearance_sp,
            });
        }
        if !self.collision_step_sp.is_finite() || self.collision_step_sp <= 0.0 {
            return Err(HoldSpecError::InvalidClearance {
                clearance_sp: self.collision_step_sp,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FermataMark {
    pub id: u64,
    pub staff_id: u16,
    pub tick: u64,
    pub style: FermataStyle,
    pub placement: FermataPlacement,
    pub anchor: HoldAnchor,
    pub override_multiplier: Option<f64>,
    pub extra_hold_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FermataLayoutItem {
    pub mark_id: u64,
    pub staff_id: u16,
    pub tick: u64,
    pub style: FermataStyle,
    pub placement: FermataPlacement,
    pub anchor_kind: AnchorTargetKind,
    pub center_x_sp: f64,
    pub rect_sp: LayoutRectSp,
    pub collision_shifts: usize,
    pub effective_multiplier: f64,
    pub barline_pause_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CaesuraStyle {
    StandardDoubleSlash,
    ThickDoubleSlash,
    ShortSlash,
    Curved,
}

impl CaesuraStyle {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::StandardDoubleSlash => "常规双斜线休止顿号",
            Self::ThickDoubleSlash => "加粗双斜线休止顿号",
            Self::ShortSlash => "短促双斜线休止顿号",
            Self::Curved => "弧形双斜线休止顿号",
        }
    }

    pub fn default_pause_ms(self) -> f64 {
        match self {
            Self::StandardDoubleSlash => 650.0,
            Self::ThickDoubleSlash => 1100.0,
            Self::ShortSlash => 320.0,
            Self::Curved => 850.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaesuraMark {
    pub id: u64,
    pub bar_index: u32,
    pub tick: u64,
    pub style: CaesuraStyle,
    pub pause_duration_ms: Option<f64>,
    pub anchor_x_sp: f64,
    pub align_all_staves: bool,
    pub target_staff_ids: BTreeSet<u16>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CaesuraAlignmentItem {
    pub tick: u64,
    pub bar_index: u32,
    pub style: CaesuraStyle,
    pub source_mark_ids: Vec<u64>,
    pub aligned_pause_ms: f64,
    pub affected_staff_ids: BTreeSet<u16>,
    pub staff_rects_sp: BTreeMap<u16, LayoutRectSp>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BreathMarkStyle {
    Comma,
    TickV,
    Upbow,
    Slash,
}

impl BreathMarkStyle {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Comma => "逗号换气记号",
            Self::TickV => "尖角换气记号",
            Self::Upbow => "上弓形换气记号",
            Self::Slash => "斜线换气记号",
        }
    }

    pub fn default_shorten_percent(self) -> f64 {
        match self {
            Self::Comma => 18.0,
            Self::TickV => 12.0,
            Self::Upbow => 15.0,
            Self::Slash => 22.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BreathMark {
    pub id: u64,
    pub staff_id: u16,
    pub voice_id: u8,
    pub tick: u64,
    pub preceding_note_id: u64,
    pub style: BreathMarkStyle,
    pub shorten_percent: Option<f64>,
    pub min_remaining_ticks: u64,
    pub anchor_x_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BreathTrimResult {
    pub mark_id: u64,
    pub staff_id: u16,
    pub voice_id: u8,
    pub preceding_note_id: u64,
    pub style: BreathMarkStyle,
    pub requested_percent: f64,
    pub applied_percent: f64,
    pub original_duration_ticks: u64,
    pub trimmed_duration_ticks: u64,
    pub gap_ticks: u64,
    pub gap_ms: f64,
    pub rect_sp: LayoutRectSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreEventSpan {
    pub event_id: u64,
    pub staff_id: u16,
    pub voice_id: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub is_rest: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreTimingContext {
    pub ppq: u32,
    pub tempo_bpm: f64,
    pub staff_ids: BTreeSet<u16>,
    pub max_breath_shorten_percent: f64,
}

impl ScoreTimingContext {
    pub fn new(ppq: u32, tempo_bpm: f64, staff_ids: BTreeSet<u16>) -> Result<Self, HoldSpecError> {
        let ctx = Self {
            ppq,
            tempo_bpm,
            staff_ids,
            max_breath_shorten_percent: DEFAULT_MAX_BREATH_SHORTEN_PERCENT,
        };
        ctx.validate()?;
        Ok(ctx)
    }

    pub fn validate(&self) -> Result<(), HoldSpecError> {
        if self.ppq == 0 || !self.tempo_bpm.is_finite() || self.tempo_bpm <= 0.0 {
            return Err(HoldSpecError::InvalidTiming {
                ppq: self.ppq,
                tempo_bpm: self.tempo_bpm,
            });
        }
        if self.staff_ids.is_empty() {
            return Err(HoldSpecError::EmptyStaffSet);
        }
        if !self.max_breath_shorten_percent.is_finite()
            || self.max_breath_shorten_percent <= 0.0
            || self.max_breath_shorten_percent > 90.0
        {
            return Err(HoldSpecError::InvalidShortenPercent {
                mark_id: 0,
                shorten_percent: self.max_breath_shorten_percent,
                max_percent: 90.0,
            });
        }
        Ok(())
    }

    pub fn ticks_to_ms(&self, ticks: u64) -> f64 {
        let ms_per_quarter = 60_000.0 / self.tempo_bpm;
        (ticks as f64 / self.ppq as f64) * ms_per_quarter
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoldPlaybackEvent {
    pub event_id: u64,
    pub staff_id: u16,
    pub voice_id: u8,
    pub is_rest: bool,
    pub original_start_tick: u64,
    pub original_duration_ticks: u64,
    pub trimmed_duration_ticks: u64,
    pub playback_start_ms: f64,
    pub playback_duration_ms: f64,
    pub fermata_multiplier: f64,
    pub extra_hold_ms: f64,
    pub breath_gap_ms: f64,
    pub caesura_pause_before_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoldPlaybackPlan {
    pub fermata_layouts: Vec<FermataLayoutItem>,
    pub caesura_alignments: Vec<CaesuraAlignmentItem>,
    pub breath_trims: Vec<BreathTrimResult>,
    pub playback_events: Vec<HoldPlaybackEvent>,
    pub tick_inserted_pause_ms: BTreeMap<u64, f64>,
    pub total_original_duration_ms: f64,
    pub total_stretched_duration_ms: f64,
    pub total_added_hold_ms: f64,
}

fn validate_finite(label: &str, value: f64) -> Result<(), HoldSpecError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(HoldSpecError::NonFiniteCoordinate {
            label: label.to_string(),
            value,
        })
    }
}

fn validate_fermata_anchor(anchor: &HoldAnchor) -> Result<(), HoldSpecError> {
    validate_finite("anchor.center_x_sp", anchor.center_x_sp())?;
    match anchor {
        HoldAnchor::Note {
            note_bottom_sp,
            note_top_sp,
            stem_tip_sp,
            ..
        } => {
            validate_finite("note_bottom_sp", *note_bottom_sp)?;
            validate_finite("note_top_sp", *note_top_sp)?;
            if let Some(tip) = stem_tip_sp {
                validate_finite("stem_tip_sp", *tip)?;
            }
        }
        HoldAnchor::Rest {
            rest_bottom_sp,
            rest_top_sp,
            ..
        } => {
            validate_finite("rest_bottom_sp", *rest_bottom_sp)?;
            validate_finite("rest_top_sp", *rest_top_sp)?;
        }
        HoldAnchor::Barline { .. } => {}
    }
    Ok(())
}

pub fn resolve_fermata_layout(
    mark: &FermataMark,
    geometry: &StaffGeometryConfig,
    existing_obstacles: &[LayoutRectSp],
) -> Result<FermataLayoutItem, HoldSpecError> {
    geometry.validate()?;
    validate_fermata_anchor(&mark.anchor)?;
    if !mark.extra_hold_ms.is_finite() || mark.extra_hold_ms < 0.0 {
        return Err(HoldSpecError::InvalidPauseDuration {
            mark_id: mark.id,
            pause_ms: mark.extra_hold_ms,
        });
    }
    let effective_multiplier = match mark.override_multiplier {
        Some(m) if m.is_finite() && m >= 1.0 => m,
        Some(m) => {
            return Err(HoldSpecError::InvalidStretchMultiplier {
                mark_id: mark.id,
                multiplier: m,
            });
        }
        None => mark.style.default_multiplier(),
    };

    let (glyph_w, glyph_h) = mark.style.glyph_size_sp();
    let center_x = mark.anchor.center_x_sp();
    let half_w = glyph_w * 0.5;

    let (anchor_top_sp, anchor_bottom_sp) = match &mark.anchor {
        HoldAnchor::Note {
            note_bottom_sp,
            note_top_sp,
            stem_tip_sp,
            ..
        } => {
            let mut top = *note_top_sp;
            let mut bottom = *note_bottom_sp;
            if let Some(tip) = stem_tip_sp {
                if *tip > top {
                    top = *tip;
                }
                if *tip < bottom {
                    bottom = *tip;
                }
            }
            (top, bottom)
        }
        HoldAnchor::Rest {
            rest_bottom_sp,
            rest_top_sp,
            ..
        } => (*rest_top_sp, *rest_bottom_sp),
        HoldAnchor::Barline { .. } => (geometry.staff_top_sp, geometry.staff_bottom_sp),
    };

    let mut rect = match mark.placement {
        FermataPlacement::Above => {
            let base_y = anchor_top_sp.max(geometry.staff_top_sp) + geometry.clearance_sp;
            LayoutRectSp {
                left_sp: center_x - half_w,
                right_sp: center_x + half_w,
                bottom_sp: base_y,
                top_sp: base_y + glyph_h,
            }
        }
        FermataPlacement::Below => {
            let base_top = anchor_bottom_sp.min(geometry.staff_bottom_sp) - geometry.clearance_sp;
            LayoutRectSp {
                left_sp: center_x - half_w,
                right_sp: center_x + half_w,
                bottom_sp: base_top - glyph_h,
                top_sp: base_top,
            }
        }
    };

    let direction = match mark.placement {
        FermataPlacement::Above => 1.0,
        FermataPlacement::Below => -1.0,
    };

    let mut shifts = 0usize;
    while shifts < MAX_COLLISION_ITERATIONS {
        let hit = existing_obstacles
            .iter()
            .filter(|obs| obs.is_finite())
            .any(|obs| rect.intersects(*obs, EPSILON));
        if !hit {
            break;
        }
        rect = rect.shifted_y(direction * geometry.collision_step_sp);
        shifts += 1;
    }

    let barline_pause_ms = if mark.anchor.kind() == AnchorTargetKind::Barline {
        mark.style.default_min_extra_ms() + mark.extra_hold_ms
    } else {
        0.0
    };

    Ok(FermataLayoutItem {
        mark_id: mark.id,
        staff_id: mark.staff_id,
        tick: mark.tick,
        style: mark.style,
        placement: mark.placement,
        anchor_kind: mark.anchor.kind(),
        center_x_sp: center_x,
        rect_sp: rect,
        collision_shifts: shifts,
        effective_multiplier,
        barline_pause_ms,
    })
}

pub fn align_caesura_marks(
    marks: &[CaesuraMark],
    all_staff_ids: &BTreeSet<u16>,
    geometry: &StaffGeometryConfig,
) -> Result<Vec<CaesuraAlignmentItem>, HoldSpecError> {
    if all_staff_ids.is_empty() {
        return Err(HoldSpecError::EmptyStaffSet);
    }
    geometry.validate()?;

    let mut seen_ids = BTreeSet::new();
    let mut grouped: BTreeMap<u64, Vec<&CaesuraMark>> = BTreeMap::new();
    for mark in marks {
        if !seen_ids.insert(mark.id) {
            return Err(HoldSpecError::DuplicateMarkId {
                kind: "休止顿号".to_string(),
                mark_id: mark.id,
            });
        }
        validate_finite("caesura.anchor_x_sp", mark.anchor_x_sp)?;
        let pause_ms = mark
            .pause_duration_ms
            .unwrap_or_else(|| mark.style.default_pause_ms());
        if !pause_ms.is_finite() || pause_ms < 0.0 {
            return Err(HoldSpecError::InvalidPauseDuration {
                mark_id: mark.id,
                pause_ms,
            });
        }
        grouped.entry(mark.tick).or_default().push(mark);
    }

    let mut result = Vec::with_capacity(grouped.len());
    for (tick, group) in grouped {
        let mut aligned_pause_ms = 0.0_f64;
        let mut style = CaesuraStyle::StandardDoubleSlash;
        let mut bar_index = u32::MAX;
        let mut anchor_x_sp = 0.0_f64;
        let mut source_mark_ids = Vec::with_capacity(group.len());
        let mut affected_staff_ids = BTreeSet::new();

        for mark in group {
            let pause_ms = mark
                .pause_duration_ms
                .unwrap_or_else(|| mark.style.default_pause_ms());
            if pause_ms >= aligned_pause_ms {
                aligned_pause_ms = pause_ms;
                style = mark.style;
                anchor_x_sp = mark.anchor_x_sp;
            }
            if mark.bar_index < bar_index {
                bar_index = mark.bar_index;
            }
            source_mark_ids.push(mark.id);
            if mark.align_all_staves || mark.target_staff_ids.is_empty() {
                for staff_id in all_staff_ids {
                    affected_staff_ids.insert(*staff_id);
                }
            } else {
                for staff_id in &mark.target_staff_ids {
                    affected_staff_ids.insert(*staff_id);
                }
            }
        }
        source_mark_ids.sort_unstable();

        let half_w = DEFAULT_CAESURA_WIDTH_SP * 0.5;
        let base_bottom = geometry.staff_top_sp + geometry.clearance_sp * 0.5;
        let mut staff_rects_sp = BTreeMap::new();
        for staff_id in &affected_staff_ids {
            staff_rects_sp.insert(
                *staff_id,
                LayoutRectSp {
                    left_sp: anchor_x_sp - half_w,
                    right_sp: anchor_x_sp + half_w,
                    bottom_sp: base_bottom,
                    top_sp: base_bottom + DEFAULT_CAESURA_HEIGHT_SP,
                },
            );
        }

        result.push(CaesuraAlignmentItem {
            tick,
            bar_index,
            style,
            source_mark_ids,
            aligned_pause_ms,
            affected_staff_ids,
            staff_rects_sp,
        });
    }

    Ok(result)
}

pub fn compute_breath_mark_trim(
    mark: &BreathMark,
    preceding_duration_ticks: u64,
    timing: &ScoreTimingContext,
    geometry: &StaffGeometryConfig,
) -> Result<BreathTrimResult, HoldSpecError> {
    timing.validate()?;
    geometry.validate()?;
    validate_finite("breath.anchor_x_sp", mark.anchor_x_sp)?;
    if preceding_duration_ticks == 0 {
        return Err(HoldSpecError::InvalidDurationTicks {
            event_id: mark.preceding_note_id,
            duration_ticks: preceding_duration_ticks,
        });
    }
    let requested_percent = mark
        .shorten_percent
        .unwrap_or_else(|| mark.style.default_shorten_percent());
    if !requested_percent.is_finite()
        || requested_percent <= 0.0
        || requested_percent > timing.max_breath_shorten_percent
    {
        return Err(HoldSpecError::InvalidShortenPercent {
            mark_id: mark.id,
            shorten_percent: requested_percent,
            max_percent: timing.max_breath_shorten_percent,
        });
    }

    let min_remaining = if mark.min_remaining_ticks == 0 {
        DEFAULT_MIN_BREATH_REMAINING_TICKS.min(preceding_duration_ticks.saturating_sub(1))
    } else {
        mark.min_remaining_ticks
    };
    if min_remaining >= preceding_duration_ticks {
        return Err(HoldSpecError::InvalidMinRemainingTicks {
            mark_id: mark.id,
            min_remaining_ticks: min_remaining,
            original_duration_ticks: preceding_duration_ticks,
        });
    }

    let raw_gap = ((preceding_duration_ticks as f64) * (requested_percent / 100.0)).round() as u64;
    let max_allowed_gap = preceding_duration_ticks - min_remaining;
    let gap_ticks = raw_gap.clamp(1.min(max_allowed_gap), max_allowed_gap);
    let trimmed_duration_ticks = preceding_duration_ticks - gap_ticks;
    let applied_percent = (gap_ticks as f64 / preceding_duration_ticks as f64) * 100.0;
    let gap_ms = timing.ticks_to_ms(gap_ticks);

    let half_w = DEFAULT_BREATH_WIDTH_SP * 0.5;
    let bottom = geometry.staff_top_sp + geometry.clearance_sp * 0.5;
    let rect_sp = LayoutRectSp {
        left_sp: mark.anchor_x_sp - half_w,
        right_sp: mark.anchor_x_sp + half_w,
        bottom_sp: bottom,
        top_sp: bottom + DEFAULT_BREATH_HEIGHT_SP,
    };

    Ok(BreathTrimResult {
        mark_id: mark.id,
        staff_id: mark.staff_id,
        voice_id: mark.voice_id,
        preceding_note_id: mark.preceding_note_id,
        style: mark.style,
        requested_percent,
        applied_percent,
        original_duration_ticks: preceding_duration_ticks,
        trimmed_duration_ticks,
        gap_ticks,
        gap_ms,
        rect_sp,
    })
}

pub fn build_hold_playback_plan(
    timing: &ScoreTimingContext,
    geometry: &StaffGeometryConfig,
    events: &[ScoreEventSpan],
    fermatas: &[FermataMark],
    caesuras: &[CaesuraMark],
    breath_marks: &[BreathMark],
    extra_obstacles_by_staff: &BTreeMap<u16, Vec<LayoutRectSp>>,
) -> Result<HoldPlaybackPlan, HoldSpecError> {
    timing.validate()?;
    geometry.validate()?;

    let mut event_map: BTreeMap<u64, &ScoreEventSpan> = BTreeMap::new();
    for event in events {
        if event.duration_ticks == 0 {
            return Err(HoldSpecError::InvalidDurationTicks {
                event_id: event.event_id,
                duration_ticks: event.duration_ticks,
            });
        }
        if event_map.insert(event.event_id, event).is_some() {
            return Err(HoldSpecError::DuplicateEventId {
                event_id: event.event_id,
            });
        }
    }

    let mut seen_fermata_ids = BTreeSet::new();
    let mut staff_obstacles = extra_obstacles_by_staff.clone();
    let mut fermata_layouts = Vec::with_capacity(fermatas.len());
    let mut fermata_by_event: BTreeMap<u64, (f64, f64)> = BTreeMap::new();
    let mut tick_inserted_pause_ms: BTreeMap<u64, f64> = BTreeMap::new();

    for mark in fermatas {
        if !seen_fermata_ids.insert(mark.id) {
            return Err(HoldSpecError::DuplicateMarkId {
                kind: "延长记号".to_string(),
                mark_id: mark.id,
            });
        }
        if let Some(event_id) = mark.anchor.event_id()
            && !event_map.contains_key(&event_id)
        {
            return Err(HoldSpecError::AnchorEventNotFound {
                mark_id: mark.id,
                event_id,
            });
        }
        let obstacles = staff_obstacles.entry(mark.staff_id).or_default();
        let laid_out = resolve_fermata_layout(mark, geometry, obstacles)?;
        obstacles.push(laid_out.rect_sp);
        if let Some(event_id) = mark.anchor.event_id() {
            let entry = fermata_by_event.entry(event_id).or_insert((1.0, 0.0));
            if laid_out.effective_multiplier > entry.0 {
                entry.0 = laid_out.effective_multiplier;
            }
            if mark.extra_hold_ms > entry.1 {
                entry.1 = mark.extra_hold_ms;
            }
        } else if laid_out.barline_pause_ms > 0.0 {
            let entry = tick_inserted_pause_ms.entry(mark.tick).or_insert(0.0);
            if laid_out.barline_pause_ms > *entry {
                *entry = laid_out.barline_pause_ms;
            }
        }
        fermata_layouts.push(laid_out);
    }

    let caesura_alignments = align_caesura_marks(caesuras, &timing.staff_ids, geometry)?;
    for item in &caesura_alignments {
        let entry = tick_inserted_pause_ms.entry(item.tick).or_insert(0.0);
        *entry += item.aligned_pause_ms;
    }

    let mut seen_breath_ids = BTreeSet::new();
    let mut breath_trims = Vec::with_capacity(breath_marks.len());
    let mut breath_by_note: BTreeMap<u64, &BreathTrimResult> = BTreeMap::new();
    let mut breath_gap_by_note: BTreeMap<u64, (u64, f64)> = BTreeMap::new();
    for mark in breath_marks {
        if !seen_breath_ids.insert(mark.id) {
            return Err(HoldSpecError::DuplicateMarkId {
                kind: "换气记号".to_string(),
                mark_id: mark.id,
            });
        }
        let Some(note) = event_map.get(&mark.preceding_note_id) else {
            return Err(HoldSpecError::PrecedingNoteNotFound {
                mark_id: mark.id,
                note_id: mark.preceding_note_id,
            });
        };
        let trim = compute_breath_mark_trim(mark, note.duration_ticks, timing, geometry)?;
        breath_gap_by_note.insert(
            mark.preceding_note_id,
            (trim.trimmed_duration_ticks, trim.gap_ms),
        );
        breath_trims.push(trim);
    }
    for trim in &breath_trims {
        breath_by_note.insert(trim.preceding_note_id, trim);
    }

    let mut sorted_events: Vec<&ScoreEventSpan> = events.iter().collect();
    sorted_events.sort_by_key(|e| (e.start_tick, e.staff_id, e.voice_id, e.event_id));

    let mut span_stretch_by_tick: BTreeMap<u64, f64> = BTreeMap::new();
    for event in &sorted_events {
        if let Some((mult, extra_ms)) = fermata_by_event.get(&event.event_id) {
            let base_ms = timing.ticks_to_ms(event.duration_ticks);
            let added = (base_ms * (*mult - 1.0)) + *extra_ms;
            let entry = span_stretch_by_tick.entry(event.start_tick).or_insert(0.0);
            if added > *entry {
                *entry = added;
            }
        }
    }

    let mut cumulative_shift_events: BTreeMap<u64, f64> = BTreeMap::new();
    let mut all_ticks = BTreeSet::new();
    for tick in tick_inserted_pause_ms.keys() {
        all_ticks.insert(*tick);
    }
    for tick in span_stretch_by_tick.keys() {
        all_ticks.insert(*tick);
    }
    for tick in all_ticks {
        let pause_here = tick_inserted_pause_ms.get(&tick).copied().unwrap_or(0.0);
        let stretch_here = span_stretch_by_tick.get(&tick).copied().unwrap_or(0.0);
        cumulative_shift_events.insert(tick, pause_here + stretch_here);
    }

    let mut playback_events = Vec::with_capacity(sorted_events.len());
    let mut total_original_duration_ms = 0.0_f64;
    let mut total_stretched_duration_ms = 0.0_f64;

    for event in sorted_events {
        let orig_start_ms = timing.ticks_to_ms(event.start_tick);
        let orig_dur_ms = timing.ticks_to_ms(event.duration_ticks);
        let orig_end_ms = orig_start_ms + orig_dur_ms;
        if orig_end_ms > total_original_duration_ms {
            total_original_duration_ms = orig_end_ms;
        }

        let mut shift_before_ms = 0.0_f64;
        for (tick, added) in &cumulative_shift_events {
            if *tick < event.start_tick {
                shift_before_ms += *added;
            }
        }
        let caesura_pause_before_ms = tick_inserted_pause_ms
            .get(&event.start_tick)
            .copied()
            .unwrap_or(0.0);

        let (trimmed_ticks, breath_gap_ms) = breath_gap_by_note
            .get(&event.event_id)
            .copied()
            .unwrap_or((event.duration_ticks, 0.0));
        let (fermata_multiplier, extra_hold_ms) = fermata_by_event
            .get(&event.event_id)
            .copied()
            .unwrap_or((1.0, 0.0));

        let trimmed_dur_ms = timing.ticks_to_ms(trimmed_ticks);
        let playback_duration_ms = trimmed_dur_ms * fermata_multiplier + extra_hold_ms;
        let playback_start_ms = orig_start_ms + shift_before_ms + caesura_pause_before_ms;
        let playback_end_ms = playback_start_ms + playback_duration_ms;

        if playback_end_ms > total_stretched_duration_ms {
            total_stretched_duration_ms = playback_end_ms;
        }

        let _ = breath_by_note.get(&event.event_id);

        playback_events.push(HoldPlaybackEvent {
            event_id: event.event_id,
            staff_id: event.staff_id,
            voice_id: event.voice_id,
            is_rest: event.is_rest,
            original_start_tick: event.start_tick,
            original_duration_ticks: event.duration_ticks,
            trimmed_duration_ticks: trimmed_ticks,
            playback_start_ms,
            playback_duration_ms,
            fermata_multiplier,
            extra_hold_ms,
            breath_gap_ms,
            caesura_pause_before_ms,
        });
    }

    let total_added_hold_ms = (total_stretched_duration_ms - total_original_duration_ms).max(0.0);

    Ok(HoldPlaybackPlan {
        fermata_layouts,
        caesura_alignments,
        breath_trims,
        playback_events,
        tick_inserted_pause_ms,
        total_original_duration_ms,
        total_stretched_duration_ms,
        total_added_hold_ms,
    })
}

#[cfg(test)]
mod tests;
