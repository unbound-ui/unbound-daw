use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const EPS: f64 = 1.0e-6;
const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const SINE_HANDLE: f64 = 0.364212423249;

#[derive(Debug, Clone, PartialEq)]
pub enum ArpeggioSpecError {
    InvalidChordNoteCount(u64, usize),
    DuplicateIdentifier(String, u64),
    UnknownStaffId(u64, u16),
    CrossSystemSpanUnsupported(u64, u32, u32),
    InvalidGeometry(String),
    InvalidMetricValue(String, f64),
    OverlappingGrandStaffBands(u16, u16),
    InvalidPlaybackConfig(String),
    InvalidNoteParameter(u64, String),
    AccidentalReferencesUnknownNote(u64, u64),
}

impl fmt::Display for ArpeggioSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChordNoteCount(id, c) => write!(
                f,
                "琶音记号 {} 至少需要两个音符构成和弦，当前仅有 {} 个音符",
                id, c
            ),
            Self::DuplicateIdentifier(kind, id) => write!(f, "存在重复的{}编号 {}", kind, id),
            Self::UnknownStaffId(a, s) => write!(f, "琶音记号 {} 引用了未注册的谱表编号 {}", a, s),
            Self::CrossSystemSpanUnsupported(a, s1, s2) => write!(
                f,
                "琶音记号 {} 不允许跨越不同谱行系统（系统 {} 与系统 {}）",
                a, s1, s2
            ),
            Self::InvalidGeometry(ctx) => write!(f, "无效的几何参数：{}", ctx),
            Self::InvalidMetricValue(n, v) => write!(f, "无效的制谱度量参数 {}：{}", n, v),
            Self::OverlappingGrandStaffBands(u, l) => {
                write!(f, "大谱表中谱表 {} 与谱表 {} 的纵向区域发生重叠", u, l)
            }
            Self::InvalidPlaybackConfig(r) => write!(f, "琶音回放展开参数无效：{}", r),
            Self::InvalidNoteParameter(n, r) => write!(f, "音符 {} 参数无效：{}", n, r),
            Self::AccidentalReferencesUnknownNote(a, n) => write!(
                f,
                "琶音记号 {} 的变音记号引用了不在当前和弦中的音符编号 {}",
                a, n
            ),
        }
    }
}

impl Error for ArpeggioSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2Sp {
    pub x_sp: f64,
    pub y_sp: f64,
}

impl Point2Sp {
    pub fn new(x_sp: f64, y_sp: f64) -> Result<Self, ArpeggioSpecError> {
        if !x_sp.is_finite() || !y_sp.is_finite() {
            let bad = if !x_sp.is_finite() { x_sp } else { y_sp };
            return Err(ArpeggioSpecError::InvalidMetricValue(
                "二维坐标点".into(),
                bad,
            ));
        }
        Ok(Self { x_sp, y_sp })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBoxSp {
    pub min_x_sp: f64,
    pub min_y_sp: f64,
    pub max_x_sp: f64,
    pub max_y_sp: f64,
}

impl BoundingBoxSp {
    pub fn new(
        min_x_sp: f64,
        min_y_sp: f64,
        max_x_sp: f64,
        max_y_sp: f64,
        ctx: &str,
    ) -> Result<Self, ArpeggioSpecError> {
        let b = Self {
            min_x_sp,
            min_y_sp,
            max_x_sp,
            max_y_sp,
        };
        b.validate(ctx)?;
        Ok(b)
    }

    pub fn validate(&self, ctx: &str) -> Result<(), ArpeggioSpecError> {
        let ok = [self.min_x_sp, self.min_y_sp, self.max_x_sp, self.max_y_sp]
            .iter()
            .all(|v| v.is_finite())
            && self.min_x_sp <= self.max_x_sp
            && self.min_y_sp <= self.max_y_sp;
        if !ok {
            return Err(ArpeggioSpecError::InvalidGeometry(String::from(ctx)));
        }
        Ok(())
    }

    pub fn center_y_sp(&self) -> f64 {
        0.5 * (self.min_y_sp + self.max_y_sp)
    }

    pub fn overlap_area_sp2(&self, other: &Self) -> f64 {
        let ox = (self.max_x_sp.min(other.max_x_sp) - self.min_x_sp.max(other.min_x_sp)).max(0.0);
        let oy = (self.max_y_sp.min(other.max_y_sp) - self.min_y_sp.max(other.min_y_sp)).max(0.0);
        ox * oy
    }

    pub fn horizontal_gap_to_right(&self, right_box: &Self) -> f64 {
        right_box.min_x_sp - self.max_x_sp
    }

    pub fn vertically_overlaps(&self, min_y: f64, max_y: f64, margin: f64) -> bool {
        self.max_y_sp >= min_y - margin && self.min_y_sp <= max_y + margin
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicSegmentSp {
    pub p0: Point2Sp,
    pub p1: Point2Sp,
    pub p2: Point2Sp,
    pub p3: Point2Sp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioSignKind {
    StandardWavy,
    UpwardArrow,
    DownwardArrow,
    NonArpeggioBracket,
}

impl ArpeggioSignKind {
    pub fn default_direction(self) -> ArpeggioDirection {
        match self {
            Self::StandardWavy | Self::UpwardArrow => ArpeggioDirection::BottomToTop,
            Self::DownwardArrow => ArpeggioDirection::TopToBottom,
            Self::NonArpeggioBracket => ArpeggioDirection::SimultaneousNonArpeggio,
        }
    }

    pub fn arrow_anchor(self) -> ArpeggioArrowAnchor {
        match self {
            Self::StandardWavy | Self::NonArpeggioBracket => ArpeggioArrowAnchor::None,
            Self::UpwardArrow => ArpeggioArrowAnchor::TopTip,
            Self::DownwardArrow => ArpeggioArrowAnchor::BottomTip,
        }
    }

    pub fn uses_wavy_stroke(self) -> bool {
        !matches!(self, Self::NonArpeggioBracket)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StandardWavy => "标准琶音波浪线",
            Self::UpwardArrow => "上行箭头琶音波浪线",
            Self::DownwardArrow => "下行箭头琶音波浪线",
            Self::NonArpeggioBracket => "非琶音方括号",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioDirection {
    BottomToTop,
    TopToBottom,
    SimultaneousNonArpeggio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioArrowAnchor {
    None,
    TopTip,
    BottomTip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossStaffLinkMode {
    SingleStaffOnly,
    UnifiedGrandStaffSpan,
    SplitPerHandWithAlignedX,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalGlyphKind {
    Sharp,
    Flat,
    Natural,
    DoubleSharp,
    DoubleFlat,
    CautionaryParenthesized,
}

impl AccidentalGlyphKind {
    pub fn extra_clearance_sp(self) -> f64 {
        match self {
            Self::DoubleFlat => 0.12,
            Self::CautionaryParenthesized => 0.15,
            _ => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HorizontalObstacleKind {
    Notehead,
    LedgerLine,
    AccidentalColumn,
    BarlineLeftLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioTimingAnchorMode {
    OnBeat,
    PreBeat,
    CenteredAcrossBeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioSpreadCurve {
    Linear,
    Accelerando,
    Ritardando,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioNoteOrderPolicy {
    FollowSignDirection,
    ExplicitBottomToTop,
    ExplicitTopToBottom,
    GrandStaffLowerThenUpper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArpeggioDurationPolicy {
    KeepOriginalReleaseTick,
    PreserveWrittenDuration,
    SustainToLongestChordRelease,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArpeggioVisualMetrics {
    pub wave_period_sp: f64,
    pub wave_amplitude_sp: f64,
    pub stroke_thickness_sp: f64,
    pub arrow_width_sp: f64,
    pub arrow_height_sp: f64,
    pub bracket_hook_length_sp: f64,
    pub bracket_thickness_sp: f64,
    pub vertical_overhang_top_sp: f64,
    pub vertical_overhang_bottom_sp: f64,
    pub min_clearance_to_notehead_sp: f64,
    pub min_clearance_to_accidental_sp: f64,
    pub min_clearance_to_ledger_line_sp: f64,
    pub min_clearance_to_barline_sp: f64,
    pub vertical_collision_margin_sp: f64,
    pub min_wave_cycles: usize,
}

impl Default for ArpeggioVisualMetrics {
    fn default() -> Self {
        Self {
            wave_period_sp: 1.00,
            wave_amplitude_sp: 0.32,
            stroke_thickness_sp: 0.18,
            arrow_width_sp: 0.85,
            arrow_height_sp: 0.90,
            bracket_hook_length_sp: 0.60,
            bracket_thickness_sp: 0.20,
            vertical_overhang_top_sp: 0.45,
            vertical_overhang_bottom_sp: 0.45,
            min_clearance_to_notehead_sp: 0.45,
            min_clearance_to_accidental_sp: 0.35,
            min_clearance_to_ledger_line_sp: 0.30,
            min_clearance_to_barline_sp: 0.40,
            vertical_collision_margin_sp: 0.20,
            min_wave_cycles: 2,
        }
    }
}

impl ArpeggioVisualMetrics {
    pub fn validate(&self) -> Result<(), ArpeggioSpecError> {
        for v in [
            self.wave_period_sp,
            self.wave_amplitude_sp,
            self.stroke_thickness_sp,
            self.arrow_width_sp,
            self.arrow_height_sp,
            self.bracket_hook_length_sp,
            self.bracket_thickness_sp,
        ] {
            validate_metric("正值制谱几何参数", v, false)?;
        }
        for v in [
            self.vertical_overhang_top_sp,
            self.vertical_overhang_bottom_sp,
            self.min_clearance_to_notehead_sp,
            self.min_clearance_to_accidental_sp,
            self.min_clearance_to_ledger_line_sp,
            self.min_clearance_to_barline_sp,
            self.vertical_collision_margin_sp,
        ] {
            validate_metric("非负间距与外延参数", v, true)?;
        }
        if self.min_wave_cycles == 0 {
            return Err(ArpeggioSpecError::InvalidMetricValue(
                "最小波浪周期数".into(),
                0.0,
            ));
        }
        Ok(())
    }

    pub fn glyph_width_sp(&self, sign_kind: ArpeggioSignKind) -> f64 {
        let wave_w = 2.0 * self.wave_amplitude_sp + self.stroke_thickness_sp;
        match sign_kind {
            ArpeggioSignKind::StandardWavy => wave_w,
            ArpeggioSignKind::UpwardArrow | ArpeggioSignKind::DownwardArrow => {
                wave_w.max(self.arrow_width_sp)
            }
            ArpeggioSignKind::NonArpeggioBracket => {
                self.bracket_hook_length_sp + self.bracket_thickness_sp
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StaffVerticalBand {
    pub staff_id: u16,
    pub system_index: u32,
    pub top_line_y_sp: f64,
    pub bottom_line_y_sp: f64,
}

impl StaffVerticalBand {
    pub fn new(
        staff_id: u16,
        system_index: u32,
        top_line_y_sp: f64,
        bottom_line_y_sp: f64,
    ) -> Result<Self, ArpeggioSpecError> {
        if !top_line_y_sp.is_finite()
            || !bottom_line_y_sp.is_finite()
            || top_line_y_sp >= bottom_line_y_sp
        {
            return Err(ArpeggioSpecError::InvalidGeometry(format!(
                "谱表 {} 纵向顶底线范围无效",
                staff_id
            )));
        }
        Ok(Self {
            staff_id,
            system_index,
            top_line_y_sp,
            bottom_line_y_sp,
        })
    }

    pub fn staff_height_sp(&self) -> f64 {
        self.bottom_line_y_sp - self.top_line_y_sp
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GrandStaffGeometry {
    pub staves: BTreeMap<u16, StaffVerticalBand>,
}

impl GrandStaffGeometry {
    pub fn new(bands: Vec<StaffVerticalBand>) -> Result<Self, ArpeggioSpecError> {
        use ArpeggioSpecError as E;
        if bands.is_empty() {
            return Err(E::InvalidGeometry(
                "大谱表几何配置至少需要包含一条谱表".into(),
            ));
        }
        let mut staves = BTreeMap::new();
        let mut by_sys: BTreeMap<u32, Vec<StaffVerticalBand>> = BTreeMap::new();
        for b in bands {
            StaffVerticalBand::new(
                b.staff_id,
                b.system_index,
                b.top_line_y_sp,
                b.bottom_line_y_sp,
            )?;
            if staves.insert(b.staff_id, b).is_some() {
                return Err(E::DuplicateIdentifier("谱表".into(), u64::from(b.staff_id)));
            }
            by_sys.entry(b.system_index).or_default().push(b);
        }
        for mut list in by_sys.into_values() {
            list.sort_by(cmp_bands);
            for p in list.windows(2) {
                if p[0].bottom_line_y_sp > p[1].top_line_y_sp - EPS {
                    return Err(E::OverlappingGrandStaffBands(p[0].staff_id, p[1].staff_id));
                }
            }
        }
        Ok(Self { staves })
    }

    pub fn standard_piano_grand_staff(
        sys: u32,
        treble_top: f64,
        gap: f64,
    ) -> Result<Self, ArpeggioSpecError> {
        validate_metric("大谱表谱间距", gap, false)?;
        let t = StaffVerticalBand::new(0, sys, treble_top, treble_top + 4.0)?;
        let b_top = t.bottom_line_y_sp + gap;
        Self::new(vec![t, StaffVerticalBand::new(1, sys, b_top, b_top + 4.0)?])
    }

    pub fn band_for_staff(&self, staff_id: u16) -> Option<&StaffVerticalBand> {
        self.staves.get(&staff_id)
    }

    pub fn inter_staff_bridge_heights(&self, staff_ids: &BTreeSet<u16>) -> Vec<f64> {
        let mut bands: Vec<_> = staff_ids
            .iter()
            .filter_map(|id| self.staves.get(id).copied())
            .collect();
        bands.sort_by(cmp_bands);
        bands
            .windows(2)
            .map(|p| (p[1].top_line_y_sp - p[0].bottom_line_y_sp).max(0.0))
            .collect()
    }
}

fn cmp_bands(a: &StaffVerticalBand, b: &StaffVerticalBand) -> std::cmp::Ordering {
    a.top_line_y_sp
        .total_cmp(&b.top_line_y_sp)
        .then_with(|| a.staff_id.cmp(&b.staff_id))
}

#[derive(Debug, Clone, PartialEq)]
pub struct AccidentalColumnEntry {
    pub note_id: u64,
    pub staff_id: u16,
    pub kind: AccidentalGlyphKind,
    pub column_index: u8,
    pub bbox_sp: BoundingBoxSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordNoteEntry {
    pub note_id: u64,
    pub staff_id: u16,
    pub voice_id: u8,
    pub midi_pitch: u8,
    pub staff_position_half_spaces: i16,
    pub notehead_bbox_sp: BoundingBoxSp,
    pub has_ledger_line: bool,
    pub ledger_min_x_sp: Option<f64>,
    pub stem_up: bool,
    pub velocity: u8,
    pub written_start_tick: u64,
    pub written_duration_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ArpeggioPlaybackConfig {
    pub anchor_mode: ArpeggioTimingAnchorMode,
    pub spread_curve: ArpeggioSpreadCurve,
    pub order_policy: ArpeggioNoteOrderPolicy,
    pub duration_policy: ArpeggioDurationPolicy,
    pub step_delay_ticks: u64,
    pub max_total_spread_ticks: u64,
    pub max_spread_ratio_of_shortest_note: f64,
    pub min_note_duration_ticks: u64,
    pub curve_exponent: f64,
    pub velocity_tilt_per_step: i8,
    pub ppq: u32,
    pub tempo_bpm: f64,
}

impl Default for ArpeggioPlaybackConfig {
    fn default() -> Self {
        Self {
            anchor_mode: ArpeggioTimingAnchorMode::OnBeat,
            spread_curve: ArpeggioSpreadCurve::Linear,
            order_policy: ArpeggioNoteOrderPolicy::FollowSignDirection,
            duration_policy: ArpeggioDurationPolicy::KeepOriginalReleaseTick,
            step_delay_ticks: 30,
            max_total_spread_ticks: 240,
            max_spread_ratio_of_shortest_note: 0.50,
            min_note_duration_ticks: 30,
            curve_exponent: 1.00,
            velocity_tilt_per_step: 0,
            ppq: 960,
            tempo_bpm: 120.0,
        }
    }
}

impl ArpeggioPlaybackConfig {
    pub fn validate(&self) -> Result<(), ArpeggioSpecError> {
        let ok = self.ppq > 0
            && self.tempo_bpm.is_finite()
            && self.tempo_bpm > 0.0
            && self.tempo_bpm <= 999.0
            && self.max_spread_ratio_of_shortest_note.is_finite()
            && self.max_spread_ratio_of_shortest_note > 0.0
            && self.max_spread_ratio_of_shortest_note <= 0.95
            && self.curve_exponent.is_finite()
            && (0.25..=4.0).contains(&self.curve_exponent)
            && self.min_note_duration_ticks > 0;
        if !ok {
            return Err(ArpeggioSpecError::InvalidPlaybackConfig(String::from(
                "分辨率、速度、曲线指数或时值下限参数越界",
            )));
        }
        Ok(())
    }

    pub fn ticks_to_ms(&self, ticks: i64) -> f64 {
        (ticks as f64) * (60_000.0 / self.tempo_bpm) / (self.ppq as f64)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioSpecInput {
    pub arpeggio_id: u64,
    pub measure_index: u32,
    pub beat_tick: u64,
    pub barline_right_x_sp: Option<f64>,
    pub sign_kind: ArpeggioSignKind,
    pub cross_staff_mode: CrossStaffLinkMode,
    pub notes: Vec<ChordNoteEntry>,
    pub accidentals: Vec<AccidentalColumnEntry>,
    pub playback_config: ArpeggioPlaybackConfig,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioHorizontalPlacement {
    pub glyph_left_x_sp: f64,
    pub glyph_center_x_sp: f64,
    pub glyph_right_x_sp: f64,
    pub chord_notehead_min_x_sp: f64,
    pub controlling_obstacle_min_x_sp: f64,
    pub controlling_obstacle: HorizontalObstacleKind,
    pub left_shift_from_notehead_sp: f64,
    pub required_column_left_clearance_sp: f64,
    pub accidental_avoidance_triggered: bool,
    pub avoided_accidental_count: usize,
    pub barline_clearance_ok: bool,
    pub barline_push_needed_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioVerticalSpanLayout {
    pub spanned_staff_ids: BTreeSet<u16>,
    pub is_cross_staff: bool,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
    pub usable_wave_top_y_sp: f64,
    pub usable_wave_bottom_y_sp: f64,
    pub wave_cycle_count: usize,
    pub actual_wave_period_sp: f64,
    pub inter_staff_bridge_heights_sp: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioVectorGlyph {
    pub sign_kind: ArpeggioSignKind,
    pub wave_segments: Vec<CubicSegmentSp>,
    pub arrow_triangle: Option<[Point2Sp; 3]>,
    pub bracket_segments: Vec<(Point2Sp, Point2Sp)>,
    pub glyph_bbox_sp: BoundingBoxSp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioSegmentSolution {
    pub segment_index: usize,
    pub vertical_span: ArpeggioVerticalSpanLayout,
    pub horizontal: ArpeggioHorizontalPlacement,
    pub vector_glyph: ArpeggioVectorGlyph,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioPlaybackNoteEvent {
    pub note_id: u64,
    pub staff_id: u16,
    pub midi_pitch: u8,
    pub roll_index: usize,
    pub original_start_tick: u64,
    pub expanded_start_tick: u64,
    pub signed_offset_ticks: i64,
    pub expanded_duration_ticks: u64,
    pub expanded_end_tick: u64,
    pub effective_velocity: u8,
    pub offset_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioPlaybackPlan {
    pub direction: ArpeggioDirection,
    pub anchor_mode: ArpeggioTimingAnchorMode,
    pub events: Vec<ArpeggioPlaybackNoteEvent>,
    pub effective_total_spread_ticks: u64,
    pub effective_total_spread_ms: f64,
    pub pre_beat_clamped_to_zero: bool,
    pub duration_floor_clamped_count: usize,
    pub was_capped_by_chord_duration: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioEngraveSolution {
    pub arpeggio_id: u64,
    pub measure_index: u32,
    pub beat_tick: u64,
    pub sign_kind: ArpeggioSignKind,
    pub cross_staff_mode: CrossStaffLinkMode,
    pub unified_alignment_x_sp: f64,
    pub max_required_column_left_clearance_sp: f64,
    pub segments: Vec<ArpeggioSegmentSolution>,
    pub playback_plan: ArpeggioPlaybackPlan,
}

impl ArpeggioEngraveSolution {
    pub fn solution_fingerprint(&self) -> u64 {
        let mut h = fnv_u64_slice(
            FNV_OFFSET,
            &[
                self.arpeggio_id,
                u64::from(self.measure_index),
                self.beat_tick,
                self.sign_kind as u64,
                self.cross_staff_mode as u64,
            ],
        );
        h = fnv_f64s(
            h,
            &[
                self.unified_alignment_x_sp,
                self.max_required_column_left_clearance_sp,
            ],
        );
        for s in &self.segments {
            h = fnv_u64_slice(
                h,
                &[
                    s.segment_index as u64,
                    s.vertical_span.wave_cycle_count as u64,
                ],
            );
            h = fnv_f64s(
                h,
                &[
                    s.vertical_span.top_y_sp,
                    s.vertical_span.bottom_y_sp,
                    s.horizontal.glyph_left_x_sp,
                    s.horizontal.glyph_right_x_sp,
                ],
            );
        }
        h = fnv_u64(h, self.playback_plan.effective_total_spread_ticks);
        for ev in &self.playback_plan.events {
            h = fnv_u64_slice(
                h,
                &[
                    ev.note_id,
                    ev.expanded_start_tick,
                    ev.expanded_duration_ticks,
                    u64::from(ev.effective_velocity),
                ],
            );
        }
        h
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioInvariantAudit {
    pub arpeggio_id: u64,
    pub zero_accidental_overlap: bool,
    pub zero_notehead_overlap: bool,
    pub monotonic_playback_order: bool,
    pub all_durations_above_floor: bool,
    pub cross_staff_alignment_valid: bool,
    pub barline_clearance_satisfied: bool,
    pub max_overlap_area_sp2: f64,
    pub min_actual_clearance_sp: f64,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioBatchSolution {
    pub solutions: Vec<ArpeggioEngraveSolution>,
    pub measure_max_left_clearance_sp: BTreeMap<u32, f64>,
    pub audits: Vec<ArpeggioInvariantAudit>,
    pub all_audits_passed: bool,
    pub batch_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArpeggioEngraveEngine {
    metrics: ArpeggioVisualMetrics,
    grand_staff: GrandStaffGeometry,
}

impl ArpeggioEngraveEngine {
    pub fn new(
        metrics: ArpeggioVisualMetrics,
        grand_staff: GrandStaffGeometry,
    ) -> Result<Self, ArpeggioSpecError> {
        metrics.validate()?;
        Ok(Self {
            metrics,
            grand_staff,
        })
    }

    pub fn metrics(&self) -> &ArpeggioVisualMetrics {
        &self.metrics
    }

    pub fn grand_staff(&self) -> &GrandStaffGeometry {
        &self.grand_staff
    }

    pub fn solve_single(
        &self,
        input: &ArpeggioSpecInput,
    ) -> Result<ArpeggioEngraveSolution, ArpeggioSpecError> {
        self.validate_input(input)?;
        let raw_segments: Vec<_> = self
            .partition_note_groups(input)
            .into_iter()
            .map(|g| {
                let v = self.compute_vertical_span(input.sign_kind, &g);
                let h = self.compute_horizontal_placement(input, &g, &v);
                (v, h)
            })
            .collect();

        let unified_x = raw_segments
            .iter()
            .map(|(_, h)| h.glyph_center_x_sp)
            .fold(f64::INFINITY, f64::min);
        let align_x = !matches!(input.cross_staff_mode, CrossStaffLinkMode::SingleStaffOnly);
        let (mut segments, mut max_clear) = (Vec::with_capacity(raw_segments.len()), 0.0_f64);

        for (segment_index, (vertical_span, mut h)) in raw_segments.into_iter().enumerate() {
            if align_x && h.glyph_center_x_sp > unified_x + EPS {
                let d = h.glyph_center_x_sp - unified_x;
                (h.glyph_center_x_sp, h.glyph_left_x_sp, h.glyph_right_x_sp) =
                    (unified_x, h.glyph_left_x_sp - d, h.glyph_right_x_sp - d);
                h.left_shift_from_notehead_sp =
                    (h.chord_notehead_min_x_sp - h.glyph_right_x_sp).max(0.0);
                h.required_column_left_clearance_sp =
                    (h.chord_notehead_min_x_sp - h.glyph_left_x_sp).max(0.0);
                (h.barline_clearance_ok, h.barline_push_needed_sp) =
                    self.eval_barline_clearance(h.glyph_left_x_sp, input.barline_right_x_sp);
            }
            max_clear = max_clear.max(h.required_column_left_clearance_sp);
            let vector_glyph = self.build_vector_glyph(input.sign_kind, &vertical_span, &h)?;
            segments.push(ArpeggioSegmentSolution {
                segment_index,
                vertical_span,
                horizontal: h,
                vector_glyph,
            });
        }

        Ok(ArpeggioEngraveSolution {
            arpeggio_id: input.arpeggio_id,
            measure_index: input.measure_index,
            beat_tick: input.beat_tick,
            sign_kind: input.sign_kind,
            cross_staff_mode: input.cross_staff_mode,
            unified_alignment_x_sp: unified_x,
            max_required_column_left_clearance_sp: max_clear,
            segments,
            playback_plan: self.compute_playback_plan(input),
        })
    }

    pub fn solve_batch(
        &self,
        inputs: &[ArpeggioSpecInput],
    ) -> Result<ArpeggioBatchSolution, ArpeggioSpecError> {
        let (mut seen_ids, mut ordered) = (BTreeSet::new(), BTreeMap::new());
        for (idx, item) in inputs.iter().enumerate() {
            if !seen_ids.insert(item.arpeggio_id) {
                return Err(ArpeggioSpecError::DuplicateIdentifier(
                    String::from("琶音记号"),
                    item.arpeggio_id,
                ));
            }
            ordered.insert((item.measure_index, item.beat_tick, item.arpeggio_id), idx);
        }

        let (mut solutions, mut audits) = (
            Vec::with_capacity(inputs.len()),
            Vec::with_capacity(inputs.len()),
        );
        let mut measure_max_left_clearance_sp: BTreeMap<u32, f64> = BTreeMap::new();
        let (mut all_audits_passed, mut batch_fingerprint) = (true, FNV_OFFSET);

        for idx in ordered.into_values() {
            let input = &inputs[idx];
            let sol = self.solve_single(input)?;
            let audit = self.audit_solution(input, &sol);
            all_audits_passed &= audit.passed;
            let e = measure_max_left_clearance_sp
                .entry(sol.measure_index)
                .or_insert(0.0);
            *e = (*e).max(sol.max_required_column_left_clearance_sp);
            batch_fingerprint = fnv_u64(batch_fingerprint, sol.solution_fingerprint());
            solutions.push(sol);
            audits.push(audit);
        }
        Ok(ArpeggioBatchSolution {
            solutions,
            measure_max_left_clearance_sp,
            audits,
            all_audits_passed,
            batch_fingerprint,
        })
    }

    pub fn audit_solution(
        &self,
        input: &ArpeggioSpecInput,
        sol: &ArpeggioEngraveSolution,
    ) -> ArpeggioInvariantAudit {
        let (mut max_overlap, mut min_clear) = (0.0_f64, f64::INFINITY);
        let (mut zero_acc, mut zero_head, mut bar_ok) = (true, true, true);

        for seg in &sol.segments {
            let gbox = seg.vector_glyph.glyph_bbox_sp;
            for n in input
                .notes
                .iter()
                .filter(|n| seg.vertical_span.spanned_staff_ids.contains(&n.staff_id))
            {
                let area = gbox.overlap_area_sp2(&n.notehead_bbox_sp);
                max_overlap = max_overlap.max(area);
                zero_head &= area <= EPS;
                min_clear = min_clear.min(gbox.horizontal_gap_to_right(&n.notehead_bbox_sp));
            }
            for acc in input
                .accidentals
                .iter()
                .filter(|a| seg.vertical_span.spanned_staff_ids.contains(&a.staff_id))
            {
                let area = gbox.overlap_area_sp2(&acc.bbox_sp);
                max_overlap = max_overlap.max(area);
                zero_acc &= area <= EPS;
                if acc.bbox_sp.vertically_overlaps(
                    seg.vertical_span.top_y_sp,
                    seg.vertical_span.bottom_y_sp,
                    self.metrics.vertical_collision_margin_sp,
                ) {
                    min_clear = min_clear.min(gbox.horizontal_gap_to_right(&acc.bbox_sp));
                }
            }
            bar_ok &= seg.horizontal.barline_clearance_ok;
        }
        let min_actual_clearance_sp = if min_clear.is_finite() {
            min_clear
        } else {
            0.0
        };
        let monotonic = sol
            .playback_plan
            .events
            .windows(2)
            .all(|p| p[0].expanded_start_tick <= p[1].expanded_start_tick);
        let dur_ok = sol.playback_plan.events.iter().all(|ev| {
            ev.expanded_duration_ticks >= input.playback_config.min_note_duration_ticks
                || ev.expanded_duration_ticks == find_written_duration(&input.notes, ev.note_id)
        });
        let align_ok = match input.cross_staff_mode {
            CrossStaffLinkMode::UnifiedGrandStaffSpan => sol.segments.len() == 1,
            CrossStaffLinkMode::SplitPerHandWithAlignedX => sol.segments.iter().all(|s| {
                (s.horizontal.glyph_center_x_sp - sol.unified_alignment_x_sp).abs() <= EPS
            }),
            CrossStaffLinkMode::SingleStaffOnly => !sol.segments.is_empty(),
        };

        ArpeggioInvariantAudit {
            arpeggio_id: input.arpeggio_id,
            zero_accidental_overlap: zero_acc,
            zero_notehead_overlap: zero_head,
            monotonic_playback_order: monotonic,
            all_durations_above_floor: dur_ok,
            cross_staff_alignment_valid: align_ok,
            barline_clearance_satisfied: bar_ok,
            max_overlap_area_sp2: max_overlap,
            min_actual_clearance_sp,
            passed: zero_acc && zero_head && monotonic && dur_ok && align_ok && bar_ok,
        }
    }

    fn eval_barline_clearance(&self, left_x: f64, bar_x: Option<f64>) -> (bool, f64) {
        bar_x.map_or((true, 0.0), |bx| {
            let req = bx + self.metrics.min_clearance_to_barline_sp;
            if left_x + EPS < req {
                (false, req - left_x)
            } else {
                (true, 0.0)
            }
        })
    }

    fn validate_input(&self, input: &ArpeggioSpecInput) -> Result<(), ArpeggioSpecError> {
        use ArpeggioSpecError as E;
        input.playback_config.validate()?;
        let aid = input.arpeggio_id;
        if input.notes.len() < 2 {
            return Err(E::InvalidChordNoteCount(aid, input.notes.len()));
        }
        if let Some(bx) = input.barline_right_x_sp
            && !bx.is_finite()
        {
            return Err(E::InvalidMetricValue("小节线右边界横坐标".into(), bx));
        }

        let (mut note_ids, mut first_sys) = (BTreeSet::new(), None);
        for n in &input.notes {
            if !note_ids.insert(n.note_id) {
                return Err(E::DuplicateIdentifier("音符".into(), n.note_id));
            }
            if n.midi_pitch > 127
                || n.velocity == 0
                || n.velocity > 127
                || n.written_duration_ticks == 0
            {
                return Err(E::InvalidNoteParameter(
                    n.note_id,
                    "音高、力度或书写时值越界".into(),
                ));
            }
            n.notehead_bbox_sp.validate("和弦符头包围盒")?;
            if let Some(lx) = n.ledger_min_x_sp
                && !lx.is_finite()
            {
                return Err(E::InvalidMetricValue("加线左边界横坐标".into(), lx));
            }
            let band = self
                .grand_staff
                .band_for_staff(n.staff_id)
                .ok_or(E::UnknownStaffId(aid, n.staff_id))?;
            if let Some(sys) = first_sys {
                if sys != band.system_index {
                    return Err(E::CrossSystemSpanUnsupported(aid, sys, band.system_index));
                }
            } else {
                first_sys = Some(band.system_index);
            }
        }
        for acc in &input.accidentals {
            if !note_ids.contains(&acc.note_id) {
                return Err(E::AccidentalReferencesUnknownNote(aid, acc.note_id));
            }
            if self.grand_staff.band_for_staff(acc.staff_id).is_none() {
                return Err(E::UnknownStaffId(aid, acc.staff_id));
            }
            acc.bbox_sp.validate("变音记号包围盒")?;
        }
        Ok(())
    }

    fn partition_note_groups<'a>(
        &self,
        input: &'a ArpeggioSpecInput,
    ) -> Vec<Vec<&'a ChordNoteEntry>> {
        if matches!(
            input.cross_staff_mode,
            CrossStaffLinkMode::UnifiedGrandStaffSpan
        ) {
            return vec![input.notes.iter().collect()];
        }
        let mut grouped: BTreeMap<u16, Vec<&'a ChordNoteEntry>> = BTreeMap::new();
        for note in &input.notes {
            grouped.entry(note.staff_id).or_default().push(note);
        }
        let mut ordered: Vec<(f64, u16, Vec<&'a ChordNoteEntry>)> = grouped
            .into_iter()
            .map(|(sid, notes)| {
                (
                    self.grand_staff
                        .band_for_staff(sid)
                        .map_or(0.0, |b| b.top_line_y_sp),
                    sid,
                    notes,
                )
            })
            .collect();
        ordered.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        ordered.into_iter().map(|(_, _, notes)| notes).collect()
    }

    fn compute_vertical_span(
        &self,
        sign_kind: ArpeggioSignKind,
        notes: &[&ChordNoteEntry],
    ) -> ArpeggioVerticalSpanLayout {
        let mut staff_ids = BTreeSet::new();
        let (mut min_y, mut max_y) = (f64::INFINITY, f64::NEG_INFINITY);
        for n in notes {
            staff_ids.insert(n.staff_id);
            min_y = min_y.min(n.notehead_bbox_sp.min_y_sp);
            max_y = max_y.max(n.notehead_bbox_sp.max_y_sp);
        }
        let (top_y, bot_y) = (
            min_y - self.metrics.vertical_overhang_top_sp,
            max_y + self.metrics.vertical_overhang_bottom_sp,
        );
        let min_h = (self.metrics.min_wave_cycles as f64) * self.metrics.wave_period_sp;
        let ah = self.metrics.arrow_height_sp;
        let (wt, wb, ft, fb) = match sign_kind.arrow_anchor() {
            ArpeggioArrowAnchor::None => (top_y, bot_y, top_y, bot_y),
            ArpeggioArrowAnchor::TopTip => {
                let wt = top_y + ah;
                let wb = if bot_y - wt >= self.metrics.wave_period_sp {
                    bot_y
                } else {
                    wt + min_h
                };
                (wt, wb, top_y, wb)
            }
            ArpeggioArrowAnchor::BottomTip => {
                let wb = bot_y - ah;
                if wb - top_y >= self.metrics.wave_period_sp {
                    (top_y, wb, top_y, bot_y)
                } else {
                    (top_y, top_y + min_h, top_y, top_y + min_h + ah)
                }
            }
        };
        let (cycles, period) = if sign_kind.uses_wavy_stroke() {
            let h = (wb - wt).max(0.0);
            let c = ((h / self.metrics.wave_period_sp).round() as usize)
                .max(self.metrics.min_wave_cycles);
            (c, h / (c as f64))
        } else {
            (0, 0.0)
        };
        ArpeggioVerticalSpanLayout {
            is_cross_staff: staff_ids.len() > 1,
            inter_staff_bridge_heights_sp: self.grand_staff.inter_staff_bridge_heights(&staff_ids),
            spanned_staff_ids: staff_ids,
            top_y_sp: ft,
            bottom_y_sp: fb,
            usable_wave_top_y_sp: wt,
            usable_wave_bottom_y_sp: wb,
            wave_cycle_count: cycles,
            actual_wave_period_sp: period,
        }
    }

    fn compute_horizontal_placement(
        &self,
        input: &ArpeggioSpecInput,
        notes: &[&ChordNoteEntry],
        vspan: &ArpeggioVerticalSpanLayout,
    ) -> ArpeggioHorizontalPlacement {
        let head_min_x = notes
            .iter()
            .map(|n| n.notehead_bbox_sp.min_x_sp)
            .fold(f64::INFINITY, f64::min);
        let mut right_limit = head_min_x - self.metrics.min_clearance_to_notehead_sp;
        let (mut obstacle_x, mut obstacle_kind) = (head_min_x, HorizontalObstacleKind::Notehead);

        for n in notes {
            if n.has_ledger_line
                && let Some(lx) = n.ledger_min_x_sp
                && lx - self.metrics.min_clearance_to_ledger_line_sp < right_limit
            {
                (right_limit, obstacle_x, obstacle_kind) = (
                    lx - self.metrics.min_clearance_to_ledger_line_sp,
                    lx,
                    HorizontalObstacleKind::LedgerLine,
                );
            }
        }

        let (mut acc_triggered, mut avoided_acc_count) = (false, 0usize);
        for acc in &input.accidentals {
            let staff_ok = matches!(
                input.cross_staff_mode,
                CrossStaffLinkMode::UnifiedGrandStaffSpan
            ) || vspan.spanned_staff_ids.contains(&acc.staff_id);
            if !staff_ok
                || !acc.bbox_sp.vertically_overlaps(
                    vspan.top_y_sp,
                    vspan.bottom_y_sp,
                    self.metrics.vertical_collision_margin_sp,
                )
            {
                continue;
            }
            let cand = acc.bbox_sp.min_x_sp
                - (self.metrics.min_clearance_to_accidental_sp + acc.kind.extra_clearance_sp());
            avoided_acc_count += 1;
            if cand < right_limit {
                (right_limit, obstacle_x, obstacle_kind, acc_triggered) = (
                    cand,
                    acc.bbox_sp.min_x_sp,
                    HorizontalObstacleKind::AccidentalColumn,
                    true,
                );
            }
        }

        let left_x = right_limit - self.metrics.glyph_width_sp(input.sign_kind);
        let (bar_ok, bar_push) = self.eval_barline_clearance(left_x, input.barline_right_x_sp);
        ArpeggioHorizontalPlacement {
            glyph_left_x_sp: left_x,
            glyph_center_x_sp: 0.5 * (left_x + right_limit),
            glyph_right_x_sp: right_limit,
            chord_notehead_min_x_sp: head_min_x,
            controlling_obstacle_min_x_sp: obstacle_x,
            controlling_obstacle: obstacle_kind,
            left_shift_from_notehead_sp: (head_min_x - right_limit).max(0.0),
            required_column_left_clearance_sp: (head_min_x - left_x).max(0.0),
            accidental_avoidance_triggered: acc_triggered,
            avoided_accidental_count: avoided_acc_count,
            barline_clearance_ok: bar_ok,
            barline_push_needed_sp: bar_push,
        }
    }

    fn build_vector_glyph(
        &self,
        sign_kind: ArpeggioSignKind,
        vspan: &ArpeggioVerticalSpanLayout,
        h: &ArpeggioHorizontalPlacement,
    ) -> Result<ArpeggioVectorGlyph, ArpeggioSpecError> {
        let (mut wave_segments, mut bracket_segments, mut arrow_triangle) =
            (Vec::new(), Vec::new(), None);
        let pt = |x_sp, y_sp| Point2Sp { x_sp, y_sp };
        let seg = |p0, p1, p2, p3| CubicSegmentSp { p0, p1, p2, p3 };

        if sign_kind.uses_wavy_stroke() {
            let (cx, amp, half_p) = (
                h.glyph_center_x_sp,
                self.metrics.wave_amplitude_sp,
                0.5 * vspan.actual_wave_period_sp,
            );
            let dy = half_p * SINE_HANDLE;
            let mut y = vspan.usable_wave_top_y_sp;
            for i in 0..vspan.wave_cycle_count {
                let mid = y + half_p;
                let end = if i + 1 == vspan.wave_cycle_count {
                    vspan.usable_wave_bottom_y_sp
                } else {
                    y + vspan.actual_wave_period_sp
                };
                wave_segments.push(seg(
                    pt(cx, y),
                    pt(cx + amp, y + dy),
                    pt(cx + amp, mid - dy),
                    pt(cx, mid),
                ));
                wave_segments.push(seg(
                    pt(cx, mid),
                    pt(cx - amp, mid + dy),
                    pt(cx - amp, end - dy),
                    pt(cx, end),
                ));
                y = end;
            }
            let hw = 0.5 * self.metrics.arrow_width_sp;
            arrow_triangle = match sign_kind.arrow_anchor() {
                ArpeggioArrowAnchor::None => None,
                ArpeggioArrowAnchor::TopTip => Some([
                    pt(cx, vspan.top_y_sp),
                    pt(cx - hw, vspan.usable_wave_top_y_sp),
                    pt(cx + hw, vspan.usable_wave_top_y_sp),
                ]),
                ArpeggioArrowAnchor::BottomTip => Some([
                    pt(cx, vspan.bottom_y_sp),
                    pt(cx - hw, vspan.usable_wave_bottom_y_sp),
                    pt(cx + hw, vspan.usable_wave_bottom_y_sp),
                ]),
            };
        } else {
            let sx = h.glyph_left_x_sp + 0.5 * self.metrics.bracket_thickness_sp;
            let rx = h.glyph_right_x_sp;
            let (tl, tr, bl, br) = (
                pt(sx, vspan.top_y_sp),
                pt(rx, vspan.top_y_sp),
                pt(sx, vspan.bottom_y_sp),
                pt(rx, vspan.bottom_y_sp),
            );
            bracket_segments.extend([(tr, tl), (tl, bl), (bl, br)]);
        }

        let glyph_bbox_sp = BoundingBoxSp::new(
            h.glyph_left_x_sp,
            vspan.top_y_sp,
            h.glyph_right_x_sp,
            vspan.bottom_y_sp,
            "琶音矢量图元包围盒",
        )?;
        Ok(ArpeggioVectorGlyph {
            sign_kind,
            wave_segments,
            arrow_triangle,
            bracket_segments,
            glyph_bbox_sp,
        })
    }

    fn compute_playback_plan(&self, input: &ArpeggioSpecInput) -> ArpeggioPlaybackPlan {
        let cfg = input.playback_config;
        let direction = resolve_playback_direction(input.sign_kind, cfg.order_policy);
        let ordered = self.order_notes_for_playback(&input.notes, direction, cfg.order_policy);
        let count = ordered.len();
        let sim = matches!(direction, ArpeggioDirection::SimultaneousNonArpeggio) || count <= 1;

        let shortest = ordered
            .iter()
            .map(|n| n.written_duration_ticks)
            .min()
            .map_or(cfg.min_note_duration_ticks, |v| v);
        let longest_rel = ordered
            .iter()
            .map(|n| {
                n.written_start_tick
                    .saturating_add(n.written_duration_ticks)
            })
            .max()
            .map_or(input.beat_tick, |v| v);
        let raw_spread = if sim {
            0
        } else {
            cfg.step_delay_ticks.saturating_mul((count - 1) as u64)
        };
        let ratio_cap = ((shortest as f64) * cfg.max_spread_ratio_of_shortest_note).floor() as u64;
        let was_capped = !sim && raw_spread > ratio_cap;
        let target_spread = raw_spread.min(cfg.max_total_spread_ticks.min(ratio_cap));

        let (mut pre_clamped, mut dur_clamped) = (false, 0usize);
        let mut events = Vec::with_capacity(count);
        let denom = (count.saturating_sub(1)).max(1) as f64;

        for (roll_index, n) in ordered.into_iter().enumerate() {
            let orig_start = n.written_start_tick;
            let raw_offset = if sim {
                0
            } else {
                let ratio = apply_spread_curve(
                    (roll_index as f64) / denom,
                    cfg.spread_curve,
                    cfg.curve_exponent,
                );
                let prog = (ratio * (target_spread as f64)).round() as i64;
                match cfg.anchor_mode {
                    ArpeggioTimingAnchorMode::OnBeat => prog,
                    ArpeggioTimingAnchorMode::PreBeat => prog - (target_spread as i64),
                    ArpeggioTimingAnchorMode::CenteredAcrossBeat => {
                        prog - ((target_spread / 2) as i64)
                    }
                }
            };

            let (exp_start, signed_offset) =
                if raw_offset < 0 && raw_offset.unsigned_abs() > orig_start {
                    pre_clamped = true;
                    (0u64, -(orig_start as i64))
                } else if raw_offset < 0 {
                    (orig_start - raw_offset.unsigned_abs(), raw_offset)
                } else {
                    (orig_start.saturating_add(raw_offset as u64), raw_offset)
                };

            let exp_dur = if sim {
                n.written_duration_ticks
            } else {
                let target_end = match cfg.duration_policy {
                    ArpeggioDurationPolicy::KeepOriginalReleaseTick => {
                        orig_start.saturating_add(n.written_duration_ticks)
                    }
                    ArpeggioDurationPolicy::PreserveWrittenDuration => {
                        exp_start.saturating_add(n.written_duration_ticks)
                    }
                    ArpeggioDurationPolicy::SustainToLongestChordRelease => longest_rel,
                };
                let (raw_dur, floor) = (
                    target_end.saturating_sub(exp_start),
                    cfg.min_note_duration_ticks.min(n.written_duration_ticks),
                );
                if raw_dur < floor {
                    dur_clamped += 1;
                    floor
                } else {
                    raw_dur
                }
            };

            let eff_vel = if sim {
                n.velocity
            } else {
                let delta = i32::from(cfg.velocity_tilt_per_step).saturating_mul(roll_index as i32);
                i32::from(n.velocity).saturating_add(delta).clamp(1, 127) as u8
            };

            events.push(ArpeggioPlaybackNoteEvent {
                note_id: n.note_id,
                staff_id: n.staff_id,
                midi_pitch: n.midi_pitch,
                roll_index,
                original_start_tick: orig_start,
                expanded_start_tick: exp_start,
                signed_offset_ticks: signed_offset,
                expanded_duration_ticks: exp_dur,
                expanded_end_tick: exp_start.saturating_add(exp_dur),
                effective_velocity: eff_vel,
                offset_ms: cfg.ticks_to_ms(signed_offset),
            });
        }

        let actual_spread = match (events.first(), events.last()) {
            (Some(f), Some(l)) => l.expanded_start_tick.saturating_sub(f.expanded_start_tick),
            _ => 0,
        };
        ArpeggioPlaybackPlan {
            direction,
            anchor_mode: cfg.anchor_mode,
            events,
            effective_total_spread_ticks: actual_spread,
            effective_total_spread_ms: cfg.ticks_to_ms(actual_spread as i64),
            pre_beat_clamped_to_zero: pre_clamped,
            duration_floor_clamped_count: dur_clamped,
            was_capped_by_chord_duration: was_capped,
        }
    }

    fn order_notes_for_playback<'a>(
        &self,
        notes: &'a [ChordNoteEntry],
        dir: ArpeggioDirection,
        policy: ArpeggioNoteOrderPolicy,
    ) -> Vec<&'a ChordNoteEntry> {
        let mut sorted: Vec<&'a ChordNoteEntry> = notes.iter().collect();
        let top_y = |sid| {
            self.grand_staff
                .band_for_staff(sid)
                .map_or(0.0, |v| v.top_line_y_sp)
        };
        sorted.sort_by(|a, b| {
            if matches!(policy, ArpeggioNoteOrderPolicy::GrandStaffLowerThenUpper) {
                return top_y(b.staff_id)
                    .total_cmp(&top_y(a.staff_id))
                    .then_with(|| a.midi_pitch.cmp(&b.midi_pitch))
                    .then_with(|| a.note_id.cmp(&b.note_id));
            }
            let (ca, cb) = (
                a.notehead_bbox_sp.center_y_sp(),
                b.notehead_bbox_sp.center_y_sp(),
            );
            let (p_ord, y_ord) = if matches!(dir, ArpeggioDirection::TopToBottom) {
                (b.midi_pitch.cmp(&a.midi_pitch), ca.total_cmp(&cb))
            } else {
                (a.midi_pitch.cmp(&b.midi_pitch), cb.total_cmp(&ca))
            };
            p_ord.then(y_ord).then_with(|| a.note_id.cmp(&b.note_id))
        });
        sorted
    }
}

fn validate_metric(name: &str, v: f64, allow_zero: bool) -> Result<(), ArpeggioSpecError> {
    if !v.is_finite() || (allow_zero && v < 0.0) || (!allow_zero && v <= 0.0) {
        return Err(ArpeggioSpecError::InvalidMetricValue(name.into(), v));
    }
    Ok(())
}

fn resolve_playback_direction(
    sign_kind: ArpeggioSignKind,
    policy: ArpeggioNoteOrderPolicy,
) -> ArpeggioDirection {
    if matches!(sign_kind, ArpeggioSignKind::NonArpeggioBracket) {
        return ArpeggioDirection::SimultaneousNonArpeggio;
    }
    match policy {
        ArpeggioNoteOrderPolicy::FollowSignDirection => sign_kind.default_direction(),
        ArpeggioNoteOrderPolicy::ExplicitBottomToTop
        | ArpeggioNoteOrderPolicy::GrandStaffLowerThenUpper => ArpeggioDirection::BottomToTop,
        ArpeggioNoteOrderPolicy::ExplicitTopToBottom => ArpeggioDirection::TopToBottom,
    }
}

fn apply_spread_curve(t: f64, curve: ArpeggioSpreadCurve, exponent: f64) -> f64 {
    let c = t.clamp(0.0, 1.0);
    match curve {
        ArpeggioSpreadCurve::Linear => c,
        ArpeggioSpreadCurve::Accelerando => 1.0 - (1.0 - c).powf(exponent.max(1.0)),
        ArpeggioSpreadCurve::Ritardando => c.powf(exponent.max(1.0)),
    }
}

fn find_written_duration(notes: &[ChordNoteEntry], note_id: u64) -> u64 {
    notes
        .iter()
        .find(|n| n.note_id == note_id)
        .map_or(0, |n| n.written_duration_ticks)
}

fn fnv_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_u64_slice(mut hash: u64, values: &[u64]) -> u64 {
    for &v in values {
        hash = fnv_u64(hash, v);
    }
    hash
}

fn fnv_f64s(mut hash: u64, values: &[f64]) -> u64 {
    for &v in values {
        hash = fnv_u64(hash, (if v == 0.0 { 0.0_f64 } else { v }).to_bits());
    }
    hash
}

#[cfg(test)]
mod tests;
