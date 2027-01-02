use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ArticulationKind {
    Staccato,
    Staccatissimo,
    Tenuto,
    Portato,
    Accent,
    Marcato,
}

impl ArticulationKind {
    pub fn stack_rank(self) -> u8 {
        match self {
            ArticulationKind::Staccato => 0,
            ArticulationKind::Staccatissimo => 1,
            ArticulationKind::Tenuto => 2,
            ArticulationKind::Portato => 3,
            ArticulationKind::Accent => 4,
            ArticulationKind::Marcato => 5,
        }
    }

    pub fn is_notehead_preferred(self) -> bool {
        !matches!(self, ArticulationKind::Marcato)
    }

    pub fn snaps_to_staff_space(self) -> bool {
        matches!(
            self,
            ArticulationKind::Staccato | ArticulationKind::Staccatissimo | ArticulationKind::Tenuto
        )
    }

    pub fn glyph_height_sp(self) -> f64 {
        match self {
            ArticulationKind::Staccato => 0.42,
            ArticulationKind::Staccatissimo => 0.85,
            ArticulationKind::Tenuto => 0.24,
            ArticulationKind::Portato => 0.82,
            ArticulationKind::Accent => 0.96,
            ArticulationKind::Marcato => 1.12,
        }
    }

    pub fn glyph_width_sp(self) -> f64 {
        match self {
            ArticulationKind::Staccato => 0.42,
            ArticulationKind::Staccatissimo => 0.56,
            ArticulationKind::Tenuto => 1.15,
            ArticulationKind::Portato => 1.15,
            ArticulationKind::Accent => 1.28,
            ArticulationKind::Marcato => 1.05,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            ArticulationKind::Staccato => "跳音",
            ArticulationKind::Staccatissimo => "顿音",
            ArticulationKind::Tenuto => "保持音",
            ArticulationKind::Portato => "半连音",
            ArticulationKind::Accent => "重音",
            ArticulationKind::Marcato => "强重音",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlacementSide {
    Above,
    Below,
}

impl PlacementSide {
    pub fn opposite(self) -> Self {
        match self {
            PlacementSide::Above => PlacementSide::Below,
            PlacementSide::Below => PlacementSide::Above,
        }
    }

    pub fn direction_sign(self) -> f64 {
        match self {
            PlacementSide::Above => 1.0,
            PlacementSide::Below => -1.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            PlacementSide::Above => "上方",
            PlacementSide::Below => "下方",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SideDecisionReason {
    NoteheadSidePriority,
    MarcatoAboveRule,
    ForcedVoiceSide,
    SlurOppositeFallback,
    StemSideFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlurAvoidanceOutcome {
    None,
    PlacedInsideSlur,
    ClearedOutsideSlur,
    ClearedOutsideTie,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlurSpan {
    pub id: String,
    pub side: PlacementSide,
    pub inner_y_sp: f64,
    pub outer_y_sp: f64,
    pub clearance_margin_sp: f64,
    pub allow_inside_slur: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TieSpan {
    pub id: String,
    pub side: PlacementSide,
    pub inner_y_sp: f64,
    pub outer_y_sp: f64,
    pub clearance_margin_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationStackPolicy {
    pub staff_bottom_y_sp: f64,
    pub staff_top_y_sp: f64,
    pub staff_line_clearance_sp: f64,
    pub inter_mark_gap_sp: f64,
    pub notehead_gap_sp: f64,
    pub stem_tip_gap_sp: f64,
    pub slur_clearance_sp: f64,
    pub tie_clearance_sp: f64,
    pub marcato_always_above: bool,
    pub accent_outside_slur: bool,
    pub tenuto_inside_slur: bool,
    pub staccato_inside_slur: bool,
    pub deduplicate_marks: bool,
    pub max_stack_count: usize,
}

impl Default for ArticulationStackPolicy {
    fn default() -> Self {
        Self {
            staff_bottom_y_sp: 0.0,
            staff_top_y_sp: 4.0,
            staff_line_clearance_sp: 0.22,
            inter_mark_gap_sp: 0.36,
            notehead_gap_sp: 0.45,
            stem_tip_gap_sp: 0.55,
            slur_clearance_sp: 0.35,
            tie_clearance_sp: 0.28,
            marcato_always_above: true,
            accent_outside_slur: true,
            tenuto_inside_slur: true,
            staccato_inside_slur: true,
            deduplicate_marks: true,
            max_stack_count: 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteArticulationRequest {
    pub note_id: String,
    pub x_pos_sp: f64,
    pub notehead_bottom_sp: f64,
    pub notehead_top_sp: f64,
    pub stem_direction: StemDirection,
    pub stem_tip_y_sp: Option<f64>,
    pub beam_zone: Option<(f64, f64)>,
    pub forced_side: Option<PlacementSide>,
    pub marks: Vec<ArticulationKind>,
    pub slurs: Vec<SlurSpan>,
    pub ties: Vec<TieSpan>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedArticulation {
    pub kind: ArticulationKind,
    pub side: PlacementSide,
    pub stack_index: usize,
    pub center_y_sp: f64,
    pub min_y_sp: f64,
    pub max_y_sp: f64,
    pub snapped_from_staff_line: bool,
    pub slur_avoidance: SlurAvoidanceOutcome,
    pub reason: SideDecisionReason,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteStackPlan {
    pub note_id: String,
    pub above_stack: Vec<PlacedArticulation>,
    pub below_stack: Vec<PlacedArticulation>,
    pub deduplicated_count: usize,
    pub collision_warnings: Vec<String>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArticulationStackSummary {
    pub total_notes: usize,
    pub total_marks: usize,
    pub above_count: usize,
    pub below_count: usize,
    pub inside_slur_count: usize,
    pub outside_slur_count: usize,
    pub outside_tie_count: usize,
    pub snapped_count: usize,
    pub warning_count: usize,
    pub locked_note_count: usize,
    pub digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArticulationSpecError {
    EmptyNoteId,
    EmptySlurId,
    EmptyTieId,
    InvalidStaffBounds {
        bottom_bits: u64,
        top_bits: u64,
    },
    NonFiniteValue {
        field: &'static str,
    },
    NegativeSpacing {
        field: &'static str,
    },
    InvalidNoteheadBounds {
        note_id: String,
    },
    InvalidBeamZone {
        note_id: String,
    },
    InvalidSpanBounds {
        kind: &'static str,
        span_id: String,
    },
    InvalidMaxStackCount,
    StackLimitExceeded {
        note_id: String,
        count: usize,
        limit: usize,
    },
    NoteLocked {
        note_id: String,
    },
    NoteNotFound {
        note_id: String,
    },
    DuplicateNoteId {
        note_id: String,
    },
}

impl fmt::Display for ArticulationSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ArticulationSpecError::EmptyNoteId => write!(f, "音符标识不能为空"),
            ArticulationSpecError::EmptySlurId => write!(f, "连音线标识不能为空"),
            ArticulationSpecError::EmptyTieId => write!(f, "延音线标识不能为空"),
            ArticulationSpecError::InvalidStaffBounds { .. } => {
                write!(f, "谱表上边界必须大于下边界")
            }
            ArticulationSpecError::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限数值")
            }
            ArticulationSpecError::NegativeSpacing { field } => {
                write!(f, "字段 {field} 不能为负数")
            }
            ArticulationSpecError::InvalidNoteheadBounds { note_id } => {
                write!(f, "音符 {note_id} 的符头上边界必须大于等于下边界")
            }
            ArticulationSpecError::InvalidBeamZone { note_id } => {
                write!(f, "音符 {note_id} 的符尾横梁区域上下边界无效")
            }
            ArticulationSpecError::InvalidSpanBounds { kind, span_id } => {
                write!(f, "{kind} {span_id} 的边界区间无效")
            }
            ArticulationSpecError::InvalidMaxStackCount => {
                write!(f, "最大纵向堆叠数量必须大于 0")
            }
            ArticulationSpecError::StackLimitExceeded {
                note_id,
                count,
                limit,
            } => {
                write!(f, "音符 {note_id} 奏法记号数量 {count} 超过上限 {limit}")
            }
            ArticulationSpecError::NoteLocked { note_id } => {
                write!(f, "音符 {note_id} 已锁定，拒绝覆盖或移除")
            }
            ArticulationSpecError::NoteNotFound { note_id } => {
                write!(f, "未找到音符 {note_id} 的堆叠规划")
            }
            ArticulationSpecError::DuplicateNoteId { note_id } => {
                write!(f, "音符标识 {note_id} 重复注册")
            }
        }
    }
}

impl Error for ArticulationSpecError {}

fn check_finite(value: f64, field: &'static str) -> Result<(), ArticulationSpecError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(ArticulationSpecError::NonFiniteValue { field })
    }
}

fn check_non_negative(value: f64, field: &'static str) -> Result<(), ArticulationSpecError> {
    check_finite(value, field)?;
    if value >= 0.0 {
        Ok(())
    } else {
        Err(ArticulationSpecError::NegativeSpacing { field })
    }
}

pub fn validate_policy(policy: &ArticulationStackPolicy) -> Result<(), ArticulationSpecError> {
    check_finite(policy.staff_bottom_y_sp, "staff_bottom_y_sp")?;
    check_finite(policy.staff_top_y_sp, "staff_top_y_sp")?;
    if policy.staff_top_y_sp <= policy.staff_bottom_y_sp {
        return Err(ArticulationSpecError::InvalidStaffBounds {
            bottom_bits: policy.staff_bottom_y_sp.to_bits(),
            top_bits: policy.staff_top_y_sp.to_bits(),
        });
    }
    check_non_negative(policy.staff_line_clearance_sp, "staff_line_clearance_sp")?;
    check_non_negative(policy.inter_mark_gap_sp, "inter_mark_gap_sp")?;
    check_non_negative(policy.notehead_gap_sp, "notehead_gap_sp")?;
    check_non_negative(policy.stem_tip_gap_sp, "stem_tip_gap_sp")?;
    check_non_negative(policy.slur_clearance_sp, "slur_clearance_sp")?;
    check_non_negative(policy.tie_clearance_sp, "tie_clearance_sp")?;
    if policy.max_stack_count == 0 {
        return Err(ArticulationSpecError::InvalidMaxStackCount);
    }
    Ok(())
}

fn validate_request(
    req: &NoteArticulationRequest,
    policy: &ArticulationStackPolicy,
) -> Result<(), ArticulationSpecError> {
    if req.note_id.trim().is_empty() {
        return Err(ArticulationSpecError::EmptyNoteId);
    }
    check_finite(req.x_pos_sp, "x_pos_sp")?;
    check_finite(req.notehead_bottom_sp, "notehead_bottom_sp")?;
    check_finite(req.notehead_top_sp, "notehead_top_sp")?;
    if req.notehead_top_sp < req.notehead_bottom_sp {
        return Err(ArticulationSpecError::InvalidNoteheadBounds {
            note_id: req.note_id.clone(),
        });
    }
    if let Some(tip) = req.stem_tip_y_sp {
        check_finite(tip, "stem_tip_y_sp")?;
    }
    if let Some((b_min, b_max)) = req.beam_zone {
        check_finite(b_min, "beam_zone.min")?;
        check_finite(b_max, "beam_zone.max")?;
        if b_max < b_min {
            return Err(ArticulationSpecError::InvalidBeamZone {
                note_id: req.note_id.clone(),
            });
        }
    }
    for slur in &req.slurs {
        if slur.id.trim().is_empty() {
            return Err(ArticulationSpecError::EmptySlurId);
        }
        check_finite(slur.inner_y_sp, "slur.inner_y_sp")?;
        check_finite(slur.outer_y_sp, "slur.outer_y_sp")?;
        check_non_negative(slur.clearance_margin_sp, "slur.clearance_margin_sp")?;
        let valid = match slur.side {
            PlacementSide::Above => slur.outer_y_sp >= slur.inner_y_sp,
            PlacementSide::Below => slur.outer_y_sp <= slur.inner_y_sp,
        };
        if !valid {
            return Err(ArticulationSpecError::InvalidSpanBounds {
                kind: "连音线",
                span_id: slur.id.clone(),
            });
        }
    }
    for tie in &req.ties {
        if tie.id.trim().is_empty() {
            return Err(ArticulationSpecError::EmptyTieId);
        }
        check_finite(tie.inner_y_sp, "tie.inner_y_sp")?;
        check_finite(tie.outer_y_sp, "tie.outer_y_sp")?;
        check_non_negative(tie.clearance_margin_sp, "tie.clearance_margin_sp")?;
        let valid = match tie.side {
            PlacementSide::Above => tie.outer_y_sp >= tie.inner_y_sp,
            PlacementSide::Below => tie.outer_y_sp <= tie.inner_y_sp,
        };
        if !valid {
            return Err(ArticulationSpecError::InvalidSpanBounds {
                kind: "延音线",
                span_id: tie.id.clone(),
            });
        }
    }
    if req.marks.len() > policy.max_stack_count && !policy.deduplicate_marks {
        return Err(ArticulationSpecError::StackLimitExceeded {
            note_id: req.note_id.clone(),
            count: req.marks.len(),
            limit: policy.max_stack_count,
        });
    }
    Ok(())
}

pub fn notehead_side(stem_direction: StemDirection) -> PlacementSide {
    match stem_direction {
        StemDirection::Up => PlacementSide::Below,
        StemDirection::Down => PlacementSide::Above,
    }
}

pub fn resolve_placement_side(
    kind: ArticulationKind,
    stem_direction: StemDirection,
    forced_side: Option<PlacementSide>,
    policy: &ArticulationStackPolicy,
) -> (PlacementSide, SideDecisionReason) {
    if let Some(side) = forced_side {
        return (side, SideDecisionReason::ForcedVoiceSide);
    }
    if policy.marcato_always_above && kind == ArticulationKind::Marcato {
        return (PlacementSide::Above, SideDecisionReason::MarcatoAboveRule);
    }
    if kind.is_notehead_preferred() {
        return (
            notehead_side(stem_direction),
            SideDecisionReason::NoteheadSidePriority,
        );
    }
    (
        notehead_side(stem_direction).opposite(),
        SideDecisionReason::StemSideFallback,
    )
}

fn mark_prefers_inside_slur(kind: ArticulationKind, policy: &ArticulationStackPolicy) -> bool {
    match kind {
        ArticulationKind::Staccato | ArticulationKind::Staccatissimo => policy.staccato_inside_slur,
        ArticulationKind::Tenuto | ArticulationKind::Portato => policy.tenuto_inside_slur,
        ArticulationKind::Accent | ArticulationKind::Marcato => !policy.accent_outside_slur,
    }
}

fn snap_away_from_staff_line(
    center_y: f64,
    half_h: f64,
    side: PlacementSide,
    policy: &ArticulationStackPolicy,
) -> (f64, bool) {
    let tolerance = 1e-6;
    if center_y < policy.staff_bottom_y_sp - tolerance
        || center_y > policy.staff_top_y_sp + tolerance
    {
        return (center_y, false);
    }
    let nearest_line = center_y.round();
    if nearest_line < policy.staff_bottom_y_sp - tolerance
        || nearest_line > policy.staff_top_y_sp + tolerance
    {
        return (center_y, false);
    }
    let dist = (center_y - nearest_line).abs();
    let min_clear = half_h + policy.staff_line_clearance_sp;
    if dist < min_clear {
        let sign = side.direction_sign();
        let snapped = nearest_line + sign * 0.5;
        return (snapped, true);
    }
    (center_y, false)
}

fn initial_anchor_edge(
    req: &NoteArticulationRequest,
    side: PlacementSide,
    policy: &ArticulationStackPolicy,
) -> f64 {
    let preferred = notehead_side(req.stem_direction);
    let mut edge = match side {
        PlacementSide::Above => req.notehead_top_sp + policy.notehead_gap_sp,
        PlacementSide::Below => req.notehead_bottom_sp - policy.notehead_gap_sp,
    };
    if side != preferred {
        if let Some(tip) = req.stem_tip_y_sp {
            edge = match side {
                PlacementSide::Above => edge.max(tip + policy.stem_tip_gap_sp),
                PlacementSide::Below => edge.min(tip - policy.stem_tip_gap_sp),
            };
        }
        if let Some((b_min, b_max)) = req.beam_zone {
            edge = match side {
                PlacementSide::Above => edge.max(b_max + policy.stem_tip_gap_sp),
                PlacementSide::Below => edge.min(b_min - policy.stem_tip_gap_sp),
            };
        }
    }
    edge
}

fn apply_span_avoidance(
    kind: ArticulationKind,
    side: PlacementSide,
    center_y: f64,
    half_h: f64,
    req: &NoteArticulationRequest,
    policy: &ArticulationStackPolicy,
) -> (f64, SlurAvoidanceOutcome) {
    let mut resolved = center_y;
    let mut outcome = SlurAvoidanceOutcome::None;
    let sign = side.direction_sign();

    for tie in &req.ties {
        if tie.side != side {
            continue;
        }
        let clearance = policy.tie_clearance_sp.max(tie.clearance_margin_sp);
        let mark_inner = resolved - sign * half_h;
        let mark_outer = resolved + sign * half_h;
        let overlaps = match side {
            PlacementSide::Above => {
                mark_outer + clearance > tie.inner_y_sp && mark_inner < tie.outer_y_sp + clearance
            }
            PlacementSide::Below => {
                mark_outer - clearance < tie.inner_y_sp && mark_inner > tie.outer_y_sp - clearance
            }
        };
        if overlaps {
            resolved = tie.outer_y_sp + sign * (clearance + half_h);
            outcome = SlurAvoidanceOutcome::ClearedOutsideTie;
        }
    }

    for slur in &req.slurs {
        if slur.side != side {
            continue;
        }
        let clearance = policy.slur_clearance_sp.max(slur.clearance_margin_sp);
        let wants_inside = slur.allow_inside_slur && mark_prefers_inside_slur(kind, policy);
        if wants_inside {
            let fits_inside = match side {
                PlacementSide::Above => resolved + half_h + clearance <= slur.inner_y_sp,
                PlacementSide::Below => resolved - half_h - clearance >= slur.inner_y_sp,
            };
            if fits_inside {
                if outcome == SlurAvoidanceOutcome::None {
                    outcome = SlurAvoidanceOutcome::PlacedInsideSlur;
                }
                continue;
            }
        }
        let mark_inner = resolved - sign * half_h;
        let mark_outer = resolved + sign * half_h;
        let hits_slur = match side {
            PlacementSide::Above => {
                mark_outer + clearance > slur.inner_y_sp && mark_inner < slur.outer_y_sp + clearance
            }
            PlacementSide::Below => {
                mark_outer - clearance < slur.inner_y_sp && mark_inner > slur.outer_y_sp - clearance
            }
        };
        if hits_slur {
            resolved = slur.outer_y_sp + sign * (clearance + half_h);
            outcome = SlurAvoidanceOutcome::ClearedOutsideSlur;
        }
    }

    (resolved, outcome)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(1_099_511_628_211);
    }
}

fn compute_plan_fingerprint(
    note_id: &str,
    above: &[PlacedArticulation],
    below: &[PlacedArticulation],
) -> u64 {
    let mut hash = 14_695_981_039_346_656_037_u64;
    fnv1a_update(&mut hash, note_id.as_bytes());
    for item in above.iter().chain(below.iter()) {
        fnv1a_update(&mut hash, &[item.kind.stack_rank(), item.side as u8]);
        fnv1a_update(&mut hash, &item.center_y_sp.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &[item.slur_avoidance as u8]);
    }
    hash
}

fn place_side_stack(
    side: PlacementSide,
    items: Vec<(ArticulationKind, SideDecisionReason)>,
    req: &NoteArticulationRequest,
    policy: &ArticulationStackPolicy,
) -> (Vec<PlacedArticulation>, Vec<String>) {
    let mut placed: Vec<PlacedArticulation> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let sign = side.direction_sign();
    let mut cursor_edge = initial_anchor_edge(req, side, policy);

    for (idx, (kind, reason)) in items.into_iter().enumerate() {
        let half_h = kind.glyph_height_sp() * 0.5;
        let mut center_y = cursor_edge + sign * half_h;
        let mut snapped = false;
        if kind.snaps_to_staff_space() {
            let (snapped_y, did_snap) = snap_away_from_staff_line(center_y, half_h, side, policy);
            if did_snap {
                let preserves_order = match side {
                    PlacementSide::Above => snapped_y - half_h >= cursor_edge - 1e-6,
                    PlacementSide::Below => snapped_y + half_h <= cursor_edge + 1e-6,
                };
                if preserves_order {
                    center_y = snapped_y;
                    snapped = true;
                } else {
                    center_y = snapped_y + sign * 0.5;
                    snapped = true;
                    warnings.push(format!(
                        "音符 {} {}侧 {} 记号避开谱线时顺移半谱间",
                        req.note_id,
                        side.label_zh(),
                        kind.label_zh()
                    ));
                }
            }
        }
        let (avoided_y, slur_avoidance) =
            apply_span_avoidance(kind, side, center_y, half_h, req, policy);
        if (avoided_y - center_y).abs() > 1e-9 {
            center_y = avoided_y;
            if slur_avoidance == SlurAvoidanceOutcome::ClearedOutsideSlur {
                warnings.push(format!(
                    "音符 {} {}侧 {} 记号外移以避让连音线",
                    req.note_id,
                    side.label_zh(),
                    kind.label_zh()
                ));
            } else if slur_avoidance == SlurAvoidanceOutcome::ClearedOutsideTie {
                warnings.push(format!(
                    "音符 {} {}侧 {} 记号外移以避让延音线",
                    req.note_id,
                    side.label_zh(),
                    kind.label_zh()
                ));
            }
        }
        let min_y_sp = center_y - half_h;
        let max_y_sp = center_y + half_h;
        cursor_edge = match side {
            PlacementSide::Above => max_y_sp + policy.inter_mark_gap_sp,
            PlacementSide::Below => min_y_sp - policy.inter_mark_gap_sp,
        };
        placed.push(PlacedArticulation {
            kind,
            side,
            stack_index: idx,
            center_y_sp: center_y,
            min_y_sp,
            max_y_sp,
            snapped_from_staff_line: snapped,
            slur_avoidance,
            reason,
        });
    }

    (placed, warnings)
}

pub fn layout_note_articulations(
    req: &NoteArticulationRequest,
    policy: &ArticulationStackPolicy,
) -> Result<NoteStackPlan, ArticulationSpecError> {
    validate_policy(policy)?;
    validate_request(req, policy)?;

    let mut deduplicated_count = 0_usize;
    let mut marks = req.marks.clone();
    if policy.deduplicate_marks {
        let mut seen: BTreeSet<ArticulationKind> = BTreeSet::new();
        let mut unique: Vec<ArticulationKind> = Vec::new();
        for kind in marks {
            if seen.insert(kind) {
                unique.push(kind);
            } else {
                deduplicated_count += 1;
            }
        }
        marks = unique;
    }

    if marks.len() > policy.max_stack_count {
        return Err(ArticulationSpecError::StackLimitExceeded {
            note_id: req.note_id.clone(),
            count: marks.len(),
            limit: policy.max_stack_count,
        });
    }

    marks.sort_by_key(|k| k.stack_rank());

    let mut above_items: Vec<(ArticulationKind, SideDecisionReason)> = Vec::new();
    let mut below_items: Vec<(ArticulationKind, SideDecisionReason)> = Vec::new();
    for kind in marks {
        let (side, reason) =
            resolve_placement_side(kind, req.stem_direction, req.forced_side, policy);
        match side {
            PlacementSide::Above => above_items.push((kind, reason)),
            PlacementSide::Below => below_items.push((kind, reason)),
        }
    }

    let (above_stack, mut warnings) =
        place_side_stack(PlacementSide::Above, above_items, req, policy);
    let (below_stack, below_warnings) =
        place_side_stack(PlacementSide::Below, below_items, req, policy);
    warnings.extend(below_warnings);

    let fingerprint = compute_plan_fingerprint(&req.note_id, &above_stack, &below_stack);

    Ok(NoteStackPlan {
        note_id: req.note_id.clone(),
        above_stack,
        below_stack,
        deduplicated_count,
        collision_warnings: warnings,
        fingerprint,
    })
}

#[derive(Debug, Clone)]
pub struct ScoreArticulationRegistry {
    policy: ArticulationStackPolicy,
    plans: BTreeMap<String, NoteStackPlan>,
    locked_notes: BTreeSet<String>,
}

impl ScoreArticulationRegistry {
    pub fn new(policy: ArticulationStackPolicy) -> Result<Self, ArticulationSpecError> {
        validate_policy(&policy)?;
        Ok(Self {
            policy,
            plans: BTreeMap::new(),
            locked_notes: BTreeSet::new(),
        })
    }

    pub fn policy(&self) -> &ArticulationStackPolicy {
        &self.policy
    }

    pub fn register_note(
        &mut self,
        req: &NoteArticulationRequest,
    ) -> Result<NoteStackPlan, ArticulationSpecError> {
        if self.plans.contains_key(&req.note_id) {
            return Err(ArticulationSpecError::DuplicateNoteId {
                note_id: req.note_id.clone(),
            });
        }
        let plan = layout_note_articulations(req, &self.policy)?;
        self.plans.insert(req.note_id.clone(), plan.clone());
        Ok(plan)
    }

    pub fn upsert_note(
        &mut self,
        req: &NoteArticulationRequest,
    ) -> Result<NoteStackPlan, ArticulationSpecError> {
        if self.locked_notes.contains(&req.note_id) {
            return Err(ArticulationSpecError::NoteLocked {
                note_id: req.note_id.clone(),
            });
        }
        let plan = layout_note_articulations(req, &self.policy)?;
        self.plans.insert(req.note_id.clone(), plan.clone());
        Ok(plan)
    }

    pub fn lock_note(&mut self, note_id: &str) -> Result<(), ArticulationSpecError> {
        if !self.plans.contains_key(note_id) {
            return Err(ArticulationSpecError::NoteNotFound {
                note_id: note_id.to_string(),
            });
        }
        self.locked_notes.insert(note_id.to_string());
        Ok(())
    }

    pub fn unlock_note(&mut self, note_id: &str) -> Result<(), ArticulationSpecError> {
        if !self.plans.contains_key(note_id) {
            return Err(ArticulationSpecError::NoteNotFound {
                note_id: note_id.to_string(),
            });
        }
        self.locked_notes.remove(note_id);
        Ok(())
    }

    pub fn remove_note(&mut self, note_id: &str) -> Result<NoteStackPlan, ArticulationSpecError> {
        if self.locked_notes.contains(note_id) {
            return Err(ArticulationSpecError::NoteLocked {
                note_id: note_id.to_string(),
            });
        }
        self.plans
            .remove(note_id)
            .ok_or_else(|| ArticulationSpecError::NoteNotFound {
                note_id: note_id.to_string(),
            })
    }

    pub fn get_plan(&self, note_id: &str) -> Option<&NoteStackPlan> {
        self.plans.get(note_id)
    }

    pub fn summary(&self) -> ArticulationStackSummary {
        let mut total_marks = 0_usize;
        let mut above_count = 0_usize;
        let mut below_count = 0_usize;
        let mut inside_slur_count = 0_usize;
        let mut outside_slur_count = 0_usize;
        let mut outside_tie_count = 0_usize;
        let mut snapped_count = 0_usize;
        let mut warning_count = 0_usize;
        let mut digest = 14_695_981_039_346_656_037_u64;

        for plan in self.plans.values() {
            above_count += plan.above_stack.len();
            below_count += plan.below_stack.len();
            total_marks += plan.above_stack.len() + plan.below_stack.len();
            warning_count += plan.collision_warnings.len();
            fnv1a_update(&mut digest, &plan.fingerprint.to_le_bytes());

            for item in plan.above_stack.iter().chain(plan.below_stack.iter()) {
                if item.snapped_from_staff_line {
                    snapped_count += 1;
                }
                match item.slur_avoidance {
                    SlurAvoidanceOutcome::PlacedInsideSlur => inside_slur_count += 1,
                    SlurAvoidanceOutcome::ClearedOutsideSlur => outside_slur_count += 1,
                    SlurAvoidanceOutcome::ClearedOutsideTie => outside_tie_count += 1,
                    SlurAvoidanceOutcome::None => {}
                }
            }
        }

        ArticulationStackSummary {
            total_notes: self.plans.len(),
            total_marks,
            above_count,
            below_count,
            inside_slur_count,
            outside_slur_count,
            outside_tie_count,
            snapped_count,
            warning_count,
            locked_note_count: self.locked_notes.len(),
            digest,
        }
    }
}

#[cfg(test)]
mod tests;
