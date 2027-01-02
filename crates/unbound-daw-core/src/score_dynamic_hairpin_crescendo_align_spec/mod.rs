use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DynamicMarkKind {
    Ppp,
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
    Fff,
    Fp,
    Sfz,
    Rfz,
    Sfp,
}

impl DynamicMarkKind {
    pub fn symbol_text(self) -> &'static str {
        match self {
            Self::Ppp => "ppp",
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
            Self::Fff => "fff",
            Self::Fp => "fp",
            Self::Sfz => "sfz",
            Self::Rfz => "rfz",
            Self::Sfp => "sfp",
        }
    }

    pub fn loudness_rank(self) -> u8 {
        match self {
            Self::Ppp => 1,
            Self::Pp => 2,
            Self::P => 3,
            Self::Mp => 4,
            Self::Mf => 5,
            Self::F => 6,
            Self::Ff => 7,
            Self::Fff => 8,
            Self::Fp => 6,
            Self::Sfp => 6,
            Self::Rfz => 7,
            Self::Sfz => 8,
        }
    }

    pub fn glyph_width_sp(self) -> f64 {
        match self {
            Self::P | Self::F => 1.25,
            Self::Pp | Self::Mp | Self::Mf | Self::Ff | Self::Fp => 2.15,
            Self::Ppp | Self::Fff | Self::Sfz | Self::Rfz | Self::Sfp => 3.05,
        }
    }

    pub fn glyph_height_sp(self) -> f64 {
        match self {
            Self::P | Self::Pp | Self::Ppp | Self::Mp | Self::Fp | Self::Sfp => 1.85,
            Self::F | Self::Ff | Self::Fff | Self::Mf | Self::Sfz | Self::Rfz => 1.95,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HairpinKind {
    Crescendo,
    Diminuendo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HairpinTermination {
    ClosedPoint,
    NienteCircle,
    OpenSmall,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HairpinAlignSpec {
    pub aperture_height_sp: f64,
    pub niente_circle_radius_sp: f64,
    pub open_small_height_sp: f64,
    pub stroke_width_sp: f64,
    pub dynamic_to_hairpin_gap_sp: f64,
    pub vertical_clearance_from_staff_sp: f64,
    pub collision_padding_sp: f64,
    pub max_group_gap_x_sp: f64,
    pub min_hairpin_length_sp: f64,
    pub staff_bottom_y_sp: f64,
    pub staff_top_y_sp: f64,
    pub above_staff: bool,
}

impl Default for HairpinAlignSpec {
    fn default() -> Self {
        Self {
            aperture_height_sp: 1.5,
            niente_circle_radius_sp: 0.35,
            open_small_height_sp: 0.45,
            stroke_width_sp: 0.12,
            dynamic_to_hairpin_gap_sp: 0.5,
            vertical_clearance_from_staff_sp: 1.5,
            collision_padding_sp: 0.6,
            max_group_gap_x_sp: 6.0,
            min_hairpin_length_sp: 1.2,
            staff_bottom_y_sp: 4.0,
            staff_top_y_sp: 0.0,
            above_staff: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBoxSp {
    pub min_x: f64,
    pub min_y: f64,
    pub max_x: f64,
    pub max_y: f64,
}

impl BoundingBoxSp {
    pub fn is_valid(self) -> bool {
        self.min_x.is_finite()
            && self.min_y.is_finite()
            && self.max_x.is_finite()
            && self.max_y.is_finite()
            && self.min_x <= self.max_x
            && self.min_y <= self.max_y
    }

    pub fn overlaps_x(self, other: Self) -> bool {
        self.min_x <= other.max_x && other.min_x <= self.max_x
    }

    pub fn overlaps(self, other: Self) -> bool {
        self.overlaps_x(other) && self.min_y <= other.max_y && other.min_y <= self.max_y
    }

    pub fn width(self) -> f64 {
        self.max_x - self.min_x
    }

    pub fn height(self) -> f64 {
        self.max_y - self.min_y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObstacleBoxSp {
    pub system_index: u32,
    pub staff_index: u32,
    pub bounds: BoundingBoxSp,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicAnchor {
    pub id: u64,
    pub system_index: u32,
    pub staff_index: u32,
    pub measure_index: u32,
    pub kind: DynamicMarkKind,
    pub center_x_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HairpinAnchor {
    pub id: u64,
    pub system_index: u32,
    pub staff_index: u32,
    pub measure_index_start: u32,
    pub measure_index_end: u32,
    pub kind: HairpinKind,
    pub termination: HairpinTermination,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub start_dynamic_id: Option<u64>,
    pub end_dynamic_id: Option<u64>,
    pub aperture_override_sp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignedDynamicLayout {
    pub id: u64,
    pub system_index: u32,
    pub staff_index: u32,
    pub measure_index: u32,
    pub kind: DynamicMarkKind,
    pub center_x_sp: f64,
    pub baseline_y_sp: f64,
    pub bounds: BoundingBoxSp,
    pub group_id: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignedHairpinLayout {
    pub id: u64,
    pub system_index: u32,
    pub staff_index: u32,
    pub measure_index_start: u32,
    pub measure_index_end: u32,
    pub kind: HairpinKind,
    pub termination: HairpinTermination,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub center_y_sp: f64,
    pub aperture_height_sp: f64,
    pub left_tip_y_pair: (f64, f64),
    pub right_tip_y_pair: (f64, f64),
    pub bounds: BoundingBoxSp,
    pub group_id: u64,
    pub clipped_by_dynamic: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignmentGroupSummary {
    pub group_id: u64,
    pub system_index: u32,
    pub staff_index: u32,
    pub baseline_y_sp: f64,
    pub collision_shifted_sp: f64,
    pub member_dynamic_ids: BTreeSet<u64>,
    pub member_hairpin_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DynamicHairpinPlan {
    pub dynamics: BTreeMap<u64, AlignedDynamicLayout>,
    pub hairpins: BTreeMap<u64, AlignedHairpinLayout>,
    pub groups: BTreeMap<u64, AlignmentGroupSummary>,
    pub fingerprint_hex: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplitHairpinSegment {
    pub source_id: u64,
    pub system_index: u32,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub left_half_height_sp: f64,
    pub right_half_height_sp: f64,
    pub is_continuation_head: bool,
    pub is_continuation_tail: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DynamicHairpinError {
    NonFiniteValue { field: &'static str },
    ApertureOutOfRange { value_milli_sp: i64 },
    InvalidStrokeWidth,
    InvalidSpacingParameter { field: &'static str },
    InvalidStaffBounds,
    InvalidHairpinSpan { id: u64 },
    HairpinTooShort { id: u64 },
    InvalidMeasureSpan { id: u64 },
    DuplicateDynamicId { id: u64 },
    DuplicateHairpinId { id: u64 },
    UnknownDynamicReference { hairpin_id: u64, dynamic_id: u64 },
    CrossSystemOrStaffReference { hairpin_id: u64, dynamic_id: u64 },
    InvalidObstacleBox,
    InvalidSplitGeometry,
}

impl fmt::Display for DynamicHairpinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteValue { field } => write!(f, "字段 {} 包含非有限数值", field),
            Self::ApertureOutOfRange { value_milli_sp } => {
                write!(
                    f,
                    "渐强或渐弱记号开口高度越界（当前值 {} 毫线距，允许范围 800 至 2500 毫线距）",
                    value_milli_sp
                )
            }
            Self::InvalidStrokeWidth => write!(f, "记号线宽必须位于 0.04 至 0.40 线距之间"),
            Self::InvalidSpacingParameter { field } => {
                write!(f, "间距参数 {} 必须为非负有限数值", field)
            }
            Self::InvalidStaffBounds => write!(f, "谱表下界必须大于上界且为有限数值"),
            Self::InvalidHairpinSpan { id } => {
                write!(f, "渐强或渐弱记号 {} 的起点坐标必须小于终点坐标", id)
            }
            Self::HairpinTooShort { id } => {
                write!(f, "渐强或渐弱记号 {} 避让力度记号后长度低于最小阈值", id)
            }
            Self::InvalidMeasureSpan { id } => {
                write!(f, "渐强或渐弱记号 {} 的起始小节号不能大于结束小节号", id)
            }
            Self::DuplicateDynamicId { id } => write!(f, "存在重复的力度记号编号 {}", id),
            Self::DuplicateHairpinId { id } => write!(f, "存在重复的渐强或渐弱记号编号 {}", id),
            Self::UnknownDynamicReference {
                hairpin_id,
                dynamic_id,
            } => write!(
                f,
                "渐强或渐弱记号 {} 引用了不存在的力度记号 {}",
                hairpin_id, dynamic_id
            ),
            Self::CrossSystemOrStaffReference {
                hairpin_id,
                dynamic_id,
            } => write!(
                f,
                "渐强或渐弱记号 {} 不能跨谱行或跨谱表引用力度记号 {}",
                hairpin_id, dynamic_id
            ),
            Self::InvalidObstacleBox => write!(f, "碰撞障碍包围盒坐标无效"),
            Self::InvalidSplitGeometry => write!(f, "跨谱行拆分坐标几何无效"),
        }
    }
}

impl Error for DynamicHairpinError {}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), DynamicHairpinError> {
    if !value.is_finite() {
        return Err(DynamicHairpinError::NonFiniteValue { field });
    }
    Ok(())
}

fn validate_aperture(aperture: f64) -> Result<(), DynamicHairpinError> {
    ensure_finite(aperture, "aperture_height_sp")?;
    if !(0.8..=2.5).contains(&aperture) {
        let milli = (aperture * 1000.0).round() as i64;
        return Err(DynamicHairpinError::ApertureOutOfRange {
            value_milli_sp: milli,
        });
    }
    Ok(())
}

pub fn validate_spec(spec: &HairpinAlignSpec) -> Result<(), DynamicHairpinError> {
    validate_aperture(spec.aperture_height_sp)?;
    ensure_finite(spec.niente_circle_radius_sp, "niente_circle_radius_sp")?;
    ensure_finite(spec.open_small_height_sp, "open_small_height_sp")?;
    ensure_finite(spec.stroke_width_sp, "stroke_width_sp")?;
    if !(0.04..=0.40).contains(&spec.stroke_width_sp) {
        return Err(DynamicHairpinError::InvalidStrokeWidth);
    }
    if spec.niente_circle_radius_sp < 0.0 {
        return Err(DynamicHairpinError::InvalidSpacingParameter {
            field: "niente_circle_radius_sp",
        });
    }
    if spec.open_small_height_sp < 0.0 || spec.open_small_height_sp > spec.aperture_height_sp {
        return Err(DynamicHairpinError::InvalidSpacingParameter {
            field: "open_small_height_sp",
        });
    }
    let non_neg_fields = [
        (spec.dynamic_to_hairpin_gap_sp, "dynamic_to_hairpin_gap_sp"),
        (
            spec.vertical_clearance_from_staff_sp,
            "vertical_clearance_from_staff_sp",
        ),
        (spec.collision_padding_sp, "collision_padding_sp"),
        (spec.max_group_gap_x_sp, "max_group_gap_x_sp"),
        (spec.min_hairpin_length_sp, "min_hairpin_length_sp"),
    ];
    for (val, field) in non_neg_fields {
        ensure_finite(val, field)?;
        if val < 0.0 {
            return Err(DynamicHairpinError::InvalidSpacingParameter { field });
        }
    }
    ensure_finite(spec.staff_top_y_sp, "staff_top_y_sp")?;
    ensure_finite(spec.staff_bottom_y_sp, "staff_bottom_y_sp")?;
    if spec.staff_bottom_y_sp <= spec.staff_top_y_sp {
        return Err(DynamicHairpinError::InvalidStaffBounds);
    }
    Ok(())
}

fn closed_tip_half_height(termination: HairpinTermination, spec: &HairpinAlignSpec) -> f64 {
    match termination {
        HairpinTermination::ClosedPoint => 0.0,
        HairpinTermination::NienteCircle => spec.niente_circle_radius_sp,
        HairpinTermination::OpenSmall => spec.open_small_height_sp * 0.5,
    }
}

fn dynamic_x_span(anchor: &DynamicAnchor) -> (f64, f64) {
    let half_w = anchor.kind.glyph_width_sp() * 0.5;
    (anchor.center_x_sp - half_w, anchor.center_x_sp + half_w)
}

fn span_distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    if a.1 < b.0 {
        b.0 - a.1
    } else if b.1 < a.0 {
        a.0 - b.1
    } else {
        0.0
    }
}

fn find_root(parent: &mut [usize], mut idx: usize) -> usize {
    while parent[idx] != idx {
        parent[idx] = parent[parent[idx]];
        idx = parent[idx];
    }
    idx
}

fn union_nodes(parent: &mut [usize], a: usize, b: usize) {
    let ra = find_root(parent, a);
    let rb = find_root(parent, b);
    if ra != rb {
        if ra < rb {
            parent[rb] = ra;
        } else {
            parent[ra] = rb;
        }
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn compute_plan_fingerprint(
    dynamics: &BTreeMap<u64, AlignedDynamicLayout>,
    hairpins: &BTreeMap<u64, AlignedHairpinLayout>,
    groups: &BTreeMap<u64, AlignmentGroupSummary>,
) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (id, d) in dynamics {
        hash = fnv1a_update(hash, &id.to_le_bytes());
        hash = fnv1a_update(hash, &d.group_id.to_le_bytes());
        hash = fnv1a_update(
            hash,
            &((d.baseline_y_sp * 1000.0).round() as i64).to_le_bytes(),
        );
    }
    for (id, h) in hairpins {
        hash = fnv1a_update(hash, &id.to_le_bytes());
        hash = fnv1a_update(hash, &h.group_id.to_le_bytes());
        hash = fnv1a_update(
            hash,
            &((h.start_x_sp * 1000.0).round() as i64).to_le_bytes(),
        );
        hash = fnv1a_update(hash, &((h.end_x_sp * 1000.0).round() as i64).to_le_bytes());
        hash = fnv1a_update(
            hash,
            &((h.center_y_sp * 1000.0).round() as i64).to_le_bytes(),
        );
        hash = fnv1a_update(
            hash,
            &((h.aperture_height_sp * 1000.0).round() as i64).to_le_bytes(),
        );
    }
    for (id, g) in groups {
        hash = fnv1a_update(hash, &id.to_le_bytes());
        hash = fnv1a_update(
            hash,
            &((g.baseline_y_sp * 1000.0).round() as i64).to_le_bytes(),
        );
    }
    format!("{:016x}", hash)
}

#[derive(Clone, Copy)]
enum RawItem<'a> {
    Dynamic(&'a DynamicAnchor),
    Hairpin(&'a HairpinAnchor),
}

pub fn align_dynamics_and_hairpins(
    spec: &HairpinAlignSpec,
    dynamics: &[DynamicAnchor],
    hairpins: &[HairpinAnchor],
    obstacles: &[ObstacleBoxSp],
) -> Result<DynamicHairpinPlan, DynamicHairpinError> {
    validate_spec(spec)?;

    let mut dyn_map: BTreeMap<u64, &DynamicAnchor> = BTreeMap::new();
    for anchor in dynamics {
        ensure_finite(anchor.center_x_sp, "center_x_sp")?;
        if dyn_map.insert(anchor.id, anchor).is_some() {
            return Err(DynamicHairpinError::DuplicateDynamicId { id: anchor.id });
        }
    }

    let mut hp_map: BTreeMap<u64, &HairpinAnchor> = BTreeMap::new();
    for hp in hairpins {
        ensure_finite(hp.start_x_sp, "start_x_sp")?;
        ensure_finite(hp.end_x_sp, "end_x_sp")?;
        if hp.start_x_sp >= hp.end_x_sp {
            return Err(DynamicHairpinError::InvalidHairpinSpan { id: hp.id });
        }
        if hp.measure_index_start > hp.measure_index_end {
            return Err(DynamicHairpinError::InvalidMeasureSpan { id: hp.id });
        }
        if let Some(aperture) = hp.aperture_override_sp {
            validate_aperture(aperture)?;
        }
        if hp_map.insert(hp.id, hp).is_some() {
            return Err(DynamicHairpinError::DuplicateHairpinId { id: hp.id });
        }
        for ref_id in [hp.start_dynamic_id, hp.end_dynamic_id]
            .into_iter()
            .flatten()
        {
            let dyn_ref =
                dyn_map
                    .get(&ref_id)
                    .ok_or(DynamicHairpinError::UnknownDynamicReference {
                        hairpin_id: hp.id,
                        dynamic_id: ref_id,
                    })?;
            if dyn_ref.system_index != hp.system_index || dyn_ref.staff_index != hp.staff_index {
                return Err(DynamicHairpinError::CrossSystemOrStaffReference {
                    hairpin_id: hp.id,
                    dynamic_id: ref_id,
                });
            }
        }
    }

    for obs in obstacles {
        if !obs.bounds.is_valid() {
            return Err(DynamicHairpinError::InvalidObstacleBox);
        }
    }

    let mut buckets: BTreeMap<(u32, u32), Vec<RawItem<'_>>> = BTreeMap::new();
    for d in dyn_map.values() {
        buckets
            .entry((d.system_index, d.staff_index))
            .or_default()
            .push(RawItem::Dynamic(d));
    }
    for h in hp_map.values() {
        buckets
            .entry((h.system_index, h.staff_index))
            .or_default()
            .push(RawItem::Hairpin(h));
    }

    let mut aligned_dynamics: BTreeMap<u64, AlignedDynamicLayout> = BTreeMap::new();
    let mut aligned_hairpins: BTreeMap<u64, AlignedHairpinLayout> = BTreeMap::new();
    let mut groups: BTreeMap<u64, AlignmentGroupSummary> = BTreeMap::new();
    let mut next_group_id: u64 = 1;

    for ((system_index, staff_index), items) in buckets {
        let count = items.len();
        if count == 0 {
            continue;
        }
        let mut parent: Vec<usize> = (0..count).collect();
        let mut dyn_idx_map: BTreeMap<u64, usize> = BTreeMap::new();
        let mut spans: Vec<(f64, f64)> = Vec::with_capacity(count);
        for (i, item) in items.iter().enumerate() {
            match *item {
                RawItem::Dynamic(d) => {
                    dyn_idx_map.insert(d.id, i);
                    spans.push(dynamic_x_span(d));
                }
                RawItem::Hairpin(h) => {
                    spans.push((h.start_x_sp, h.end_x_sp));
                }
            }
        }

        for (i, item) in items.iter().enumerate() {
            if let RawItem::Hairpin(h) = *item {
                for ref_id in [h.start_dynamic_id, h.end_dynamic_id].into_iter().flatten() {
                    if let Some(&j) = dyn_idx_map.get(&ref_id) {
                        union_nodes(&mut parent, i, j);
                    }
                }
            }
        }

        for i in 0..count {
            for j in (i + 1)..count {
                if span_distance(spans[i], spans[j]) <= spec.max_group_gap_x_sp {
                    union_nodes(&mut parent, i, j);
                }
            }
        }

        let mut comp_map: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for i in 0..count {
            let root = find_root(&mut parent, i);
            comp_map.entry(root).or_default().push(i);
        }

        for indices in comp_map.into_values() {
            let group_id = next_group_id;
            next_group_id += 1;

            let mut max_half_h = 0.0_f64;
            let mut min_x = f64::INFINITY;
            let mut max_x = f64::NEG_INFINITY;
            let mut member_dynamic_ids: BTreeSet<u64> = BTreeSet::new();
            let mut member_hairpin_ids: BTreeSet<u64> = BTreeSet::new();

            for &idx in &indices {
                let (sx, ex) = spans[idx];
                if sx < min_x {
                    min_x = sx;
                }
                if ex > max_x {
                    max_x = ex;
                }
                match items[idx] {
                    RawItem::Dynamic(d) => {
                        member_dynamic_ids.insert(d.id);
                        let half_h = d.kind.glyph_height_sp() * 0.5;
                        if half_h > max_half_h {
                            max_half_h = half_h;
                        }
                    }
                    RawItem::Hairpin(h) => {
                        member_hairpin_ids.insert(h.id);
                        let aperture = h.aperture_override_sp.unwrap_or(spec.aperture_height_sp);
                        let half_h = aperture * 0.5 + spec.stroke_width_sp * 0.5;
                        if half_h > max_half_h {
                            max_half_h = half_h;
                        }
                    }
                }
            }

            let base_y = if spec.above_staff {
                spec.staff_top_y_sp - spec.vertical_clearance_from_staff_sp - max_half_h
            } else {
                spec.staff_bottom_y_sp + spec.vertical_clearance_from_staff_sp + max_half_h
            };

            let mut baseline_y = base_y;
            for obs in obstacles {
                if obs.system_index != system_index || obs.staff_index != staff_index {
                    continue;
                }
                if obs.bounds.max_x < min_x || obs.bounds.min_x > max_x {
                    continue;
                }
                if spec.above_staff {
                    let required_y = obs.bounds.min_y - spec.collision_padding_sp - max_half_h;
                    if required_y < baseline_y {
                        baseline_y = required_y;
                    }
                } else {
                    let required_y = obs.bounds.max_y + spec.collision_padding_sp + max_half_h;
                    if required_y > baseline_y {
                        baseline_y = required_y;
                    }
                }
            }

            let collision_shifted_sp = (baseline_y - base_y).abs();

            for &idx in &indices {
                match items[idx] {
                    RawItem::Dynamic(d) => {
                        let (sx, ex) = dynamic_x_span(d);
                        let half_h = d.kind.glyph_height_sp() * 0.5;
                        aligned_dynamics.insert(
                            d.id,
                            AlignedDynamicLayout {
                                id: d.id,
                                system_index,
                                staff_index,
                                measure_index: d.measure_index,
                                kind: d.kind,
                                center_x_sp: d.center_x_sp,
                                baseline_y_sp: baseline_y,
                                bounds: BoundingBoxSp {
                                    min_x: sx,
                                    min_y: baseline_y - half_h,
                                    max_x: ex,
                                    max_y: baseline_y + half_h,
                                },
                                group_id,
                            },
                        );
                    }
                    RawItem::Hairpin(h) => {
                        let mut start_x = h.start_x_sp;
                        let mut end_x = h.end_x_sp;
                        let mut clipped_by_dynamic = false;

                        if let Some(sid) = h.start_dynamic_id
                            && let Some(dyn_anchor) = dyn_map.get(&sid)
                        {
                            let (_, dyn_right) = dynamic_x_span(dyn_anchor);
                            let target_start = dyn_right + spec.dynamic_to_hairpin_gap_sp;
                            if target_start > start_x {
                                start_x = target_start;
                                clipped_by_dynamic = true;
                            }
                        }

                        if let Some(eid) = h.end_dynamic_id
                            && let Some(dyn_anchor) = dyn_map.get(&eid)
                        {
                            let (dyn_left, _) = dynamic_x_span(dyn_anchor);
                            let target_end = dyn_left - spec.dynamic_to_hairpin_gap_sp;
                            if target_end < end_x {
                                end_x = target_end;
                                clipped_by_dynamic = true;
                            }
                        }

                        if end_x - start_x < spec.min_hairpin_length_sp {
                            return Err(DynamicHairpinError::HairpinTooShort { id: h.id });
                        }

                        let aperture = h.aperture_override_sp.unwrap_or(spec.aperture_height_sp);
                        let open_half = aperture * 0.5;
                        let closed_half = closed_tip_half_height(h.termination, spec);

                        let (left_half, right_half) = match h.kind {
                            HairpinKind::Crescendo => (closed_half, open_half),
                            HairpinKind::Diminuendo => (open_half, closed_half),
                        };

                        let left_tip_y_pair = (baseline_y - left_half, baseline_y + left_half);
                        let right_tip_y_pair = (baseline_y - right_half, baseline_y + right_half);
                        let stroke_half = spec.stroke_width_sp * 0.5;

                        aligned_hairpins.insert(
                            h.id,
                            AlignedHairpinLayout {
                                id: h.id,
                                system_index,
                                staff_index,
                                measure_index_start: h.measure_index_start,
                                measure_index_end: h.measure_index_end,
                                kind: h.kind,
                                termination: h.termination,
                                start_x_sp: start_x,
                                end_x_sp: end_x,
                                center_y_sp: baseline_y,
                                aperture_height_sp: aperture,
                                left_tip_y_pair,
                                right_tip_y_pair,
                                bounds: BoundingBoxSp {
                                    min_x: start_x,
                                    min_y: baseline_y - open_half - stroke_half,
                                    max_x: end_x,
                                    max_y: baseline_y + open_half + stroke_half,
                                },
                                group_id,
                                clipped_by_dynamic,
                            },
                        );
                    }
                }
            }

            groups.insert(
                group_id,
                AlignmentGroupSummary {
                    group_id,
                    system_index,
                    staff_index,
                    baseline_y_sp: baseline_y,
                    collision_shifted_sp,
                    member_dynamic_ids,
                    member_hairpin_ids,
                },
            );
        }
    }

    let fingerprint_hex = compute_plan_fingerprint(&aligned_dynamics, &aligned_hairpins, &groups);
    Ok(DynamicHairpinPlan {
        dynamics: aligned_dynamics,
        hairpins: aligned_hairpins,
        groups,
        fingerprint_hex,
    })
}

pub fn split_hairpin_across_systems(
    hairpin_id: u64,
    kind: HairpinKind,
    termination: HairpinTermination,
    aperture_height_sp: f64,
    spec: &HairpinAlignSpec,
    first_system_index: u32,
    first_start_x_sp: f64,
    first_system_end_x_sp: f64,
    second_system_index: u32,
    second_system_start_x_sp: f64,
    second_end_x_sp: f64,
) -> Result<(SplitHairpinSegment, SplitHairpinSegment), DynamicHairpinError> {
    validate_spec(spec)?;
    validate_aperture(aperture_height_sp)?;
    let vals = [
        first_start_x_sp,
        first_system_end_x_sp,
        second_system_start_x_sp,
        second_end_x_sp,
    ];
    for v in vals {
        ensure_finite(v, "split_x_sp")?;
    }
    let len_first = first_system_end_x_sp - first_start_x_sp;
    let len_second = second_end_x_sp - second_system_start_x_sp;
    if len_first <= 0.0 || len_second <= 0.0 || second_system_index <= first_system_index {
        return Err(DynamicHairpinError::InvalidSplitGeometry);
    }
    let total_len = len_first + len_second;
    let ratio = len_first / total_len;
    let open_half = aperture_height_sp * 0.5;
    let closed_half = closed_tip_half_height(termination, spec);
    let (start_half, end_half) = match kind {
        HairpinKind::Crescendo => (closed_half, open_half),
        HairpinKind::Diminuendo => (open_half, closed_half),
    };
    let mid_half = start_half + (end_half - start_half) * ratio;

    let head = SplitHairpinSegment {
        source_id: hairpin_id,
        system_index: first_system_index,
        start_x_sp: first_start_x_sp,
        end_x_sp: first_system_end_x_sp,
        left_half_height_sp: start_half,
        right_half_height_sp: mid_half,
        is_continuation_head: true,
        is_continuation_tail: false,
    };
    let tail = SplitHairpinSegment {
        source_id: hairpin_id,
        system_index: second_system_index,
        start_x_sp: second_system_start_x_sp,
        end_x_sp: second_end_x_sp,
        left_half_height_sp: mid_half,
        right_half_height_sp: end_half,
        is_continuation_head: false,
        is_continuation_tail: true,
    };
    Ok((head, tail))
}

#[cfg(test)]
mod tests;
