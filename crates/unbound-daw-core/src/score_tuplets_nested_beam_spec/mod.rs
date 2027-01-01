use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_RATIO_COMPONENT: u32 = 64;
const DEFAULT_MAX_NESTING_DEPTH: usize = 4;
const HARD_MAX_NESTING_DEPTH: usize = 8;
const MAX_BEAM_LEVEL: u8 = 5;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let rem = a % b;
        a = b;
        b = rem;
    }
    if a == 0 { 1 } else { a }
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    let mut acc = hash;
    for byte in value.to_le_bytes() {
        acc = fnv1a_byte(acc, byte);
    }
    acc
}

fn fnv1a_u128(hash: u64, value: u128) -> u64 {
    let mut acc = hash;
    for byte in value.to_le_bytes() {
        acc = fnv1a_byte(acc, byte);
    }
    acc
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TupletBeamError {
    ZeroDenominator,
    ArithmeticOverflow {
        operation: &'static str,
    },
    NegativeDuration {
        numerator: i128,
        denominator: u128,
    },
    InvalidRatioComponent {
        actual: u32,
        normal: u32,
    },
    InvalidMaxNestingDepth {
        depth: usize,
    },
    NestingDepthExceeded {
        node_id: u64,
        depth: usize,
        limit: usize,
    },
    DeclaredDepthMismatch {
        node_id: u64,
        declared_depth: usize,
        actual_depth: usize,
    },
    EmptyTupletNode {
        node_id: u64,
    },
    ZeroBaseDuration {
        node_id: u64,
    },
    ZeroEventDuration {
        event_id: u64,
    },
    DuplicateNodeId {
        node_id: u64,
    },
    DuplicateEventId {
        event_id: u64,
    },
    WrittenSpanMismatch {
        node_id: u64,
        planned_num: u128,
        planned_den: u128,
        actual_num: u128,
        actual_den: u128,
    },
    InvalidTimeSignature {
        numerator: u32,
        denominator: u32,
    },
    MeasureOccupiedOverflow {
        measure_index: u32,
    },
    CrossBarlineTupletRejected {
        measure_index: u32,
        node_id: u64,
        overflow_num: u128,
        overflow_den: u128,
    },
}

impl TupletBeamError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::ZeroDenominator => "有理数时值分母不能为零".to_string(),
            Self::ArithmeticOverflow { operation } => {
                format!("有理数运算发生溢出：{}", operation)
            }
            Self::NegativeDuration {
                numerator,
                denominator,
            } => format!("时值不能为负数：{}/{}", numerator, denominator),
            Self::InvalidRatioComponent { actual, normal } => format!(
                "连音比例分量超出允许范围（1..={}）：{}:{}",
                MAX_RATIO_COMPONENT, actual, normal
            ),
            Self::InvalidMaxNestingDepth { depth } => format!(
                "最大嵌套深度配置无效（允许 1..={}）：{}",
                HARD_MAX_NESTING_DEPTH, depth
            ),
            Self::NestingDepthExceeded {
                node_id,
                depth,
                limit,
            } => format!("连音节点 {} 嵌套深度 {} 超过上限 {}", node_id, depth, limit),
            Self::DeclaredDepthMismatch {
                node_id,
                declared_depth,
                actual_depth,
            } => format!(
                "连音节点 {} 声明深度 {} 与实际深度 {} 不一致",
                node_id, declared_depth, actual_depth
            ),
            Self::EmptyTupletNode { node_id } => {
                format!("连音节点 {} 不能为空", node_id)
            }
            Self::ZeroBaseDuration { node_id } => {
                format!("连音节点 {} 的基准时值必须大于零", node_id)
            }
            Self::ZeroEventDuration { event_id } => {
                format!("音符事件 {} 的书写时值必须大于零", event_id)
            }
            Self::DuplicateNodeId { node_id } => {
                format!("检测到重复的连音节点编号：{}", node_id)
            }
            Self::DuplicateEventId { event_id } => {
                format!("检测到重复的音符事件编号：{}", event_id)
            }
            Self::WrittenSpanMismatch {
                node_id,
                planned_num,
                planned_den,
                actual_num,
                actual_den,
            } => format!(
                "连音节点 {} 书写总时值 {}/{} 与目标跨度 {}/{} 不匹配",
                node_id, actual_num, actual_den, planned_num, planned_den
            ),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => format!(
                "小节拍号无效：{}/{}（分子须大于零且分母须为 2 的幂）",
                numerator, denominator
            ),
            Self::MeasureOccupiedOverflow { measure_index } => {
                format!("第 {} 小节已占用时值超过小节总容量", measure_index)
            }
            Self::CrossBarlineTupletRejected {
                measure_index,
                node_id,
                overflow_num,
                overflow_den,
            } => format!(
                "第 {} 小节无法容纳跨小节连音节点 {}，溢出时值 {}/{}",
                measure_index, node_id, overflow_num, overflow_den
            ),
        }
    }
}

impl fmt::Display for TupletBeamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for TupletBeamError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RationalDuration {
    numerator: u128,
    denominator: u128,
}

impl RationalDuration {
    pub fn zero() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }

    pub fn new(numerator: u128, denominator: u128) -> Result<Self, TupletBeamError> {
        if denominator == 0 {
            return Err(TupletBeamError::ZeroDenominator);
        }
        if numerator == 0 {
            return Ok(Self::zero());
        }
        let divisor = gcd_u128(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    pub fn from_signed(numerator: i128, denominator: u128) -> Result<Self, TupletBeamError> {
        if denominator == 0 {
            return Err(TupletBeamError::ZeroDenominator);
        }
        if numerator < 0 {
            return Err(TupletBeamError::NegativeDuration {
                numerator,
                denominator,
            });
        }
        Self::new(numerator as u128, denominator)
    }

    pub fn numerator(self) -> u128 {
        self.numerator
    }

    pub fn denominator(self) -> u128 {
        self.denominator
    }

    pub fn is_zero(self) -> bool {
        self.numerator == 0
    }

    pub fn checked_add(self, rhs: Self) -> Result<Self, TupletBeamError> {
        let divisor = gcd_u128(self.denominator, rhs.denominator);
        let lhs_scale = rhs.denominator / divisor;
        let rhs_scale = self.denominator / divisor;
        let left =
            self.numerator
                .checked_mul(lhs_scale)
                .ok_or(TupletBeamError::ArithmeticOverflow {
                    operation: "加法左项通分",
                })?;
        let right =
            rhs.numerator
                .checked_mul(rhs_scale)
                .ok_or(TupletBeamError::ArithmeticOverflow {
                    operation: "加法右项通分",
                })?;
        let sum = left
            .checked_add(right)
            .ok_or(TupletBeamError::ArithmeticOverflow {
                operation: "加法分子求和",
            })?;
        let den =
            self.denominator
                .checked_mul(lhs_scale)
                .ok_or(TupletBeamError::ArithmeticOverflow {
                    operation: "加法分母通分",
                })?;
        Self::new(sum, den)
    }

    pub fn checked_sub(self, rhs: Self) -> Result<Self, TupletBeamError> {
        let divisor = gcd_u128(self.denominator, rhs.denominator);
        let lhs_scale = rhs.denominator / divisor;
        let rhs_scale = self.denominator / divisor;
        let left =
            self.numerator
                .checked_mul(lhs_scale)
                .ok_or(TupletBeamError::ArithmeticOverflow {
                    operation: "减法左项通分",
                })?;
        let right =
            rhs.numerator
                .checked_mul(rhs_scale)
                .ok_or(TupletBeamError::ArithmeticOverflow {
                    operation: "减法右项通分",
                })?;
        let den =
            self.denominator
                .checked_mul(lhs_scale)
                .ok_or(TupletBeamError::ArithmeticOverflow {
                    operation: "减法分母通分",
                })?;
        if left < right {
            let diff = right - left;
            return Err(TupletBeamError::NegativeDuration {
                numerator: -(diff as i128),
                denominator: den,
            });
        }
        Self::new(left - right, den)
    }

    pub fn checked_mul(self, rhs: Self) -> Result<Self, TupletBeamError> {
        if self.is_zero() || rhs.is_zero() {
            return Ok(Self::zero());
        }
        let cross_a = gcd_u128(self.numerator, rhs.denominator);
        let cross_b = gcd_u128(rhs.numerator, self.denominator);
        let num = (self.numerator / cross_a)
            .checked_mul(rhs.numerator / cross_b)
            .ok_or(TupletBeamError::ArithmeticOverflow {
                operation: "乘法分子相乘",
            })?;
        let den = (self.denominator / cross_b)
            .checked_mul(rhs.denominator / cross_a)
            .ok_or(TupletBeamError::ArithmeticOverflow {
                operation: "乘法分母相乘",
            })?;
        Self::new(num, den)
    }

    pub fn checked_div(self, rhs: Self) -> Result<Self, TupletBeamError> {
        if rhs.is_zero() {
            return Err(TupletBeamError::ZeroDenominator);
        }
        let reciprocal = Self {
            numerator: rhs.denominator,
            denominator: rhs.numerator,
        };
        self.checked_mul(reciprocal)
    }

    pub fn checked_rem(self, rhs: Self) -> Result<Self, TupletBeamError> {
        if rhs.is_zero() {
            return Err(TupletBeamError::ZeroDenominator);
        }
        let quotient = self.checked_div(rhs)?;
        let whole = quotient.numerator / quotient.denominator;
        let used = rhs.checked_mul(Self::new(whole, 1)?)?;
        self.checked_sub(used)
    }

    pub fn floor_quotient(self, rhs: Self) -> Result<u128, TupletBeamError> {
        let quotient = self.checked_div(rhs)?;
        Ok(quotient.numerator / quotient.denominator)
    }

    pub fn to_f64(self) -> f64 {
        (self.numerator as f64) / (self.denominator as f64)
    }

    pub fn beam_level_for_written(self) -> u8 {
        if self.is_zero() {
            return 0;
        }
        let ratio = self.to_f64();
        if ratio >= 0.25 {
            0
        } else if ratio >= 0.125 {
            1
        } else if ratio >= 0.0625 {
            2
        } else if ratio >= 0.03125 {
            3
        } else if ratio >= 0.015625 {
            4
        } else {
            MAX_BEAM_LEVEL
        }
    }
}

impl PartialOrd for RationalDuration {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for RationalDuration {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let divisor = gcd_u128(self.denominator, other.denominator);
        let lhs = self.numerator.saturating_mul(other.denominator / divisor);
        let rhs = other.numerator.saturating_mul(self.denominator / divisor);
        lhs.cmp(&rhs)
    }
}

impl fmt::Display for RationalDuration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TupletRatio {
    actual: u32,
    normal: u32,
}

impl TupletRatio {
    pub fn new(actual: u32, normal: u32) -> Result<Self, TupletBeamError> {
        if actual == 0
            || normal == 0
            || actual > MAX_RATIO_COMPONENT
            || normal > MAX_RATIO_COMPONENT
        {
            return Err(TupletBeamError::InvalidRatioComponent { actual, normal });
        }
        Ok(Self { actual, normal })
    }

    pub fn duplet() -> Self {
        Self {
            actual: 2,
            normal: 3,
        }
    }

    pub fn triplet() -> Self {
        Self {
            actual: 3,
            normal: 2,
        }
    }

    pub fn quadruplet() -> Self {
        Self {
            actual: 4,
            normal: 3,
        }
    }

    pub fn quintuplet() -> Self {
        Self {
            actual: 5,
            normal: 4,
        }
    }

    pub fn sextuplet() -> Self {
        Self {
            actual: 6,
            normal: 4,
        }
    }

    pub fn septuplet() -> Self {
        Self {
            actual: 7,
            normal: 4,
        }
    }

    pub fn actual(self) -> u32 {
        self.actual
    }

    pub fn normal(self) -> u32 {
        self.normal
    }

    pub fn reduced(self) -> (u32, u32) {
        let divisor = gcd_u128(u128::from(self.actual), u128::from(self.normal)) as u32;
        (self.actual / divisor, self.normal / divisor)
    }

    pub fn scale_factor(self) -> Result<RationalDuration, TupletBeamError> {
        RationalDuration::new(u128::from(self.normal), u128::from(self.actual))
    }

    pub fn label_zh(self) -> String {
        match (self.actual, self.normal) {
            (2, 3) => "二连音（2:3）".to_string(),
            (3, 2) => "三连音（3:2）".to_string(),
            (4, 3) => "四连音（4:3）".to_string(),
            (5, 4) => "五连音（5:4）".to_string(),
            (6, 4) => "六连音（6:4）".to_string(),
            (7, 4) => "七连音（7:4）".to_string(),
            (a, n) => format!("连音（{}:{}）", a, n),
        }
    }
}

impl fmt::Display for TupletRatio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScoreEvent {
    pub event_id: u64,
    pub written_duration: RationalDuration,
    pub staff_step: i16,
    pub is_rest: bool,
    pub break_beam_before: bool,
    pub break_beam_after: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TupletEntry {
    Leaf(ScoreEvent),
    Nested(TupletNode),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletNode {
    pub node_id: u64,
    pub declared_depth: usize,
    pub ratio: TupletRatio,
    pub base_duration: RationalDuration,
    pub items: Vec<TupletEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletValidationOptions {
    pub max_nesting_depth: usize,
    pub enforce_declared_depth: bool,
    pub enforce_written_span: bool,
}

impl Default for TupletValidationOptions {
    fn default() -> Self {
        Self {
            max_nesting_depth: DEFAULT_MAX_NESTING_DEPTH,
            enforce_declared_depth: true,
            enforce_written_span: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedEvent {
    pub event_id: u64,
    pub written_duration: RationalDuration,
    pub sounding_duration: RationalDuration,
    pub effective_scale: RationalDuration,
    pub sounding_start: RationalDuration,
    pub sounding_end: RationalDuration,
    pub staff_step: i16,
    pub is_rest: bool,
    pub beam_level: u8,
    pub nesting_depth: usize,
    pub innermost_tuplet_id: u64,
    pub break_beam_before: bool,
    pub break_beam_after: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TupletTreeReport {
    pub root_node_id: u64,
    pub max_observed_depth: usize,
    pub total_tuplet_nodes: usize,
    pub total_leaf_events: usize,
    pub total_sounding_duration: RationalDuration,
    pub events: Vec<ResolvedEvent>,
    pub node_depths: BTreeMap<u64, usize>,
    pub fingerprint: u64,
}

fn validate_and_resolve_node(
    node: &TupletNode,
    current_depth: usize,
    parent_scale: RationalDuration,
    options: &TupletValidationOptions,
    seen_nodes: &mut BTreeSet<u64>,
    seen_events: &mut BTreeSet<u64>,
    node_depths: &mut BTreeMap<u64, usize>,
    max_observed_depth: &mut usize,
    cursor: &mut RationalDuration,
    out_events: &mut Vec<ResolvedEvent>,
) -> Result<RationalDuration, TupletBeamError> {
    if current_depth > options.max_nesting_depth {
        return Err(TupletBeamError::NestingDepthExceeded {
            node_id: node.node_id,
            depth: current_depth,
            limit: options.max_nesting_depth,
        });
    }
    if options.enforce_declared_depth && node.declared_depth != current_depth {
        return Err(TupletBeamError::DeclaredDepthMismatch {
            node_id: node.node_id,
            declared_depth: node.declared_depth,
            actual_depth: current_depth,
        });
    }
    if !seen_nodes.insert(node.node_id) {
        return Err(TupletBeamError::DuplicateNodeId {
            node_id: node.node_id,
        });
    }
    if node.items.is_empty() {
        return Err(TupletBeamError::EmptyTupletNode {
            node_id: node.node_id,
        });
    }
    if node.base_duration.is_zero() {
        return Err(TupletBeamError::ZeroBaseDuration {
            node_id: node.node_id,
        });
    }

    let _ = TupletRatio::new(node.ratio.actual(), node.ratio.normal())?;
    let local_scale = node.ratio.scale_factor()?;
    let effective_scale = parent_scale.checked_mul(local_scale)?;
    node_depths.insert(node.node_id, current_depth);
    if current_depth > *max_observed_depth {
        *max_observed_depth = current_depth;
    }

    let planned_written = node
        .base_duration
        .checked_mul(RationalDuration::new(u128::from(node.ratio.actual()), 1)?)?;
    let mut accumulated_written = RationalDuration::zero();

    for entry in &node.items {
        match entry {
            TupletEntry::Leaf(event) => {
                if !seen_events.insert(event.event_id) {
                    return Err(TupletBeamError::DuplicateEventId {
                        event_id: event.event_id,
                    });
                }
                if event.written_duration.is_zero() {
                    return Err(TupletBeamError::ZeroEventDuration {
                        event_id: event.event_id,
                    });
                }
                accumulated_written = accumulated_written.checked_add(event.written_duration)?;
                let sounding_duration = event.written_duration.checked_mul(effective_scale)?;
                let sounding_start = *cursor;
                let sounding_end = sounding_start.checked_add(sounding_duration)?;
                *cursor = sounding_end;
                out_events.push(ResolvedEvent {
                    event_id: event.event_id,
                    written_duration: event.written_duration,
                    sounding_duration,
                    effective_scale,
                    sounding_start,
                    sounding_end,
                    staff_step: event.staff_step,
                    is_rest: event.is_rest,
                    beam_level: if event.is_rest {
                        0
                    } else {
                        event.written_duration.beam_level_for_written()
                    },
                    nesting_depth: current_depth,
                    innermost_tuplet_id: node.node_id,
                    break_beam_before: event.break_beam_before,
                    break_beam_after: event.break_beam_after,
                });
            }
            TupletEntry::Nested(child) => {
                let child_nominal_span = validate_and_resolve_node(
                    child,
                    current_depth + 1,
                    effective_scale,
                    options,
                    seen_nodes,
                    seen_events,
                    node_depths,
                    max_observed_depth,
                    cursor,
                    out_events,
                )?;
                accumulated_written = accumulated_written.checked_add(child_nominal_span)?;
            }
        }
    }

    if options.enforce_written_span && accumulated_written != planned_written {
        return Err(TupletBeamError::WrittenSpanMismatch {
            node_id: node.node_id,
            planned_num: planned_written.numerator(),
            planned_den: planned_written.denominator(),
            actual_num: accumulated_written.numerator(),
            actual_den: accumulated_written.denominator(),
        });
    }

    node.base_duration
        .checked_mul(RationalDuration::new(u128::from(node.ratio.normal()), 1)?)
}

pub fn validate_and_resolve_tuplet_tree(
    root: &TupletNode,
    options: &TupletValidationOptions,
) -> Result<TupletTreeReport, TupletBeamError> {
    if options.max_nesting_depth == 0 || options.max_nesting_depth > HARD_MAX_NESTING_DEPTH {
        return Err(TupletBeamError::InvalidMaxNestingDepth {
            depth: options.max_nesting_depth,
        });
    }

    let mut seen_nodes = BTreeSet::new();
    let mut seen_events = BTreeSet::new();
    let mut node_depths = BTreeMap::new();
    let mut max_observed_depth = 0usize;
    let mut cursor = RationalDuration::zero();
    let mut events = Vec::new();
    let unit_scale = RationalDuration::new(1, 1)?;

    let total_sounding_duration = validate_and_resolve_node(
        root,
        1,
        unit_scale,
        options,
        &mut seen_nodes,
        &mut seen_events,
        &mut node_depths,
        &mut max_observed_depth,
        &mut cursor,
        &mut events,
    )?;

    let mut fingerprint = FNV1A_OFFSET_BASIS;
    fingerprint = fnv1a_u64(fingerprint, root.node_id);
    fingerprint = fnv1a_u64(fingerprint, max_observed_depth as u64);
    fingerprint = fnv1a_u128(fingerprint, total_sounding_duration.numerator());
    fingerprint = fnv1a_u128(fingerprint, total_sounding_duration.denominator());
    for event in &events {
        fingerprint = fnv1a_u64(fingerprint, event.event_id);
        fingerprint = fnv1a_u128(fingerprint, event.sounding_start.numerator());
        fingerprint = fnv1a_u128(fingerprint, event.sounding_start.denominator());
        fingerprint = fnv1a_u128(fingerprint, event.sounding_duration.numerator());
        fingerprint = fnv1a_u128(fingerprint, event.sounding_duration.denominator());
    }

    Ok(TupletTreeReport {
        root_node_id: root.node_id,
        max_observed_depth,
        total_tuplet_nodes: seen_nodes.len(),
        total_leaf_events: events.len(),
        total_sounding_duration,
        events,
        node_depths,
        fingerprint,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemDirection {
    Up,
    Down,
    Auto,
}

impl StemDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "符干朝上",
            Self::Down => "符干朝下",
            Self::Auto => "自动符干方向",
        }
    }
}

impl fmt::Display for StemDirection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

pub fn resolve_stem_direction(
    staff_steps: &[i16],
    middle_staff_step: i16,
    tie_prefers_down: bool,
    forced: StemDirection,
) -> StemDirection {
    match forced {
        StemDirection::Up | StemDirection::Down => return forced,
        StemDirection::Auto => {}
    }

    if staff_steps.is_empty() {
        return if tie_prefers_down {
            StemDirection::Down
        } else {
            StemDirection::Up
        };
    }

    let mut max_abs_dist: i32 = -1;
    let mut signed_sum: i32 = 0;
    let mut furthest_offset: i32 = 0;

    for &step in staff_steps {
        let offset = i32::from(step) - i32::from(middle_staff_step);
        let dist = offset.abs();
        signed_sum = signed_sum.saturating_add(offset);
        if dist > max_abs_dist {
            max_abs_dist = dist;
            furthest_offset = offset;
        }
    }

    if furthest_offset > 0 {
        StemDirection::Down
    } else if furthest_offset < 0 {
        StemDirection::Up
    } else if signed_sum > 0 {
        StemDirection::Down
    } else if signed_sum < 0 {
        StemDirection::Up
    } else if tie_prefers_down {
        StemDirection::Down
    } else {
        StemDirection::Up
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamHookDirection {
    Left,
    Right,
}

impl BeamHookDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "向左短横梁",
            Self::Right => "向右短横梁",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeamBreakReason {
    RestBoundary,
    BeatBoundary,
    TupletScopeBoundary,
    ExplicitBreak,
}

impl BeamBreakReason {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RestBoundary => "休止符断梁",
            Self::BeatBoundary => "拍线断梁",
            Self::TupletScopeBoundary => "连音作用域断梁",
            Self::ExplicitBreak => "手动断梁",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamBreakPolicy {
    pub beat_duration: RationalDuration,
    pub break_at_beat_boundary: bool,
    pub break_on_rest: bool,
    pub break_on_tuplet_scope_change: bool,
    pub tie_prefers_down: bool,
    pub middle_staff_step: i16,
    pub forced_stem_direction: StemDirection,
}

impl BeamBreakPolicy {
    pub fn standard_quarter_beat() -> Self {
        Self {
            beat_duration: RationalDuration {
                numerator: 1,
                denominator: 4,
            },
            break_at_beat_boundary: true,
            break_on_rest: true,
            break_on_tuplet_scope_change: true,
            tie_prefers_down: true,
            middle_staff_step: 0,
            forced_stem_direction: StemDirection::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeamLevelSpan {
    pub level: u8,
    pub start_event_id: u64,
    pub end_event_id: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeamHookSpec {
    pub level: u8,
    pub event_id: u64,
    pub direction: BeamHookDirection,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeamGroup {
    pub group_id: u64,
    pub tuplet_scope_id: u64,
    pub stem_direction: StemDirection,
    pub member_event_ids: Vec<u64>,
    pub max_beam_level: u8,
    pub level_spans: Vec<BeamLevelSpan>,
    pub hooks: Vec<BeamHookSpec>,
    pub break_reason_after: Option<BeamBreakReason>,
}

fn finalize_beam_group(
    group_id: u64,
    tuplet_scope_id: u64,
    members: &[&ResolvedEvent],
    policy: &BeamBreakPolicy,
    break_reason_after: Option<BeamBreakReason>,
) -> BeamGroup {
    let member_event_ids: Vec<u64> = members.iter().map(|e| e.event_id).collect();
    let staff_steps: Vec<i16> = members.iter().map(|e| e.staff_step).collect();
    let stem_direction = resolve_stem_direction(
        &staff_steps,
        policy.middle_staff_step,
        policy.tie_prefers_down,
        policy.forced_stem_direction,
    );

    let max_beam_level = members.iter().map(|e| e.beam_level).max().unwrap_or(0);
    let mut level_spans = Vec::new();
    let mut hooks = Vec::new();

    if members.len() >= 2 {
        for level in 1..=max_beam_level {
            let mut idx = 0usize;
            while idx < members.len() {
                if members[idx].beam_level < level {
                    idx += 1;
                    continue;
                }
                let start = idx;
                while idx < members.len() && members[idx].beam_level >= level {
                    idx += 1;
                }
                let end = idx - 1;
                if end > start {
                    level_spans.push(BeamLevelSpan {
                        level,
                        start_event_id: members[start].event_id,
                        end_event_id: members[end].event_id,
                    });
                } else {
                    let direction = if start == 0 {
                        BeamHookDirection::Right
                    } else if start + 1 == members.len() {
                        BeamHookDirection::Left
                    } else {
                        let left_level = members[start - 1].beam_level;
                        let right_level = members[start + 1].beam_level;
                        if right_level > left_level {
                            BeamHookDirection::Right
                        } else {
                            BeamHookDirection::Left
                        }
                    };
                    hooks.push(BeamHookSpec {
                        level,
                        event_id: members[start].event_id,
                        direction,
                    });
                }
            }
        }
    }

    BeamGroup {
        group_id,
        tuplet_scope_id,
        stem_direction,
        member_event_ids,
        max_beam_level,
        level_spans,
        hooks,
        break_reason_after,
    }
}

pub fn resolve_beam_groups(
    events: &[ResolvedEvent],
    policy: &BeamBreakPolicy,
) -> Result<Vec<BeamGroup>, TupletBeamError> {
    if policy.beat_duration.is_zero() {
        return Err(TupletBeamError::ZeroDenominator);
    }

    let mut groups = Vec::new();
    let mut current_members: Vec<&ResolvedEvent> = Vec::new();
    let mut next_group_id = 1u64;

    for event in events {
        if event.is_rest {
            if !current_members.is_empty() && policy.break_on_rest {
                let scope_id = current_members[0].innermost_tuplet_id;
                groups.push(finalize_beam_group(
                    next_group_id,
                    scope_id,
                    &current_members,
                    policy,
                    Some(BeamBreakReason::RestBoundary),
                ));
                next_group_id += 1;
                current_members.clear();
            }
            continue;
        }

        if event.beam_level == 0 {
            if !current_members.is_empty() {
                let scope_id = current_members[0].innermost_tuplet_id;
                groups.push(finalize_beam_group(
                    next_group_id,
                    scope_id,
                    &current_members,
                    policy,
                    Some(BeamBreakReason::ExplicitBreak),
                ));
                next_group_id += 1;
                current_members.clear();
            }
            continue;
        }

        if let Some(prev) = current_members.last().copied() {
            let mut break_reason = None;
            if prev.break_beam_after || event.break_beam_before {
                break_reason = Some(BeamBreakReason::ExplicitBreak);
            } else if policy.break_on_tuplet_scope_change
                && prev.innermost_tuplet_id != event.innermost_tuplet_id
            {
                break_reason = Some(BeamBreakReason::TupletScopeBoundary);
            } else if policy.break_at_beat_boundary {
                let prev_beat = prev.sounding_start.floor_quotient(policy.beat_duration)?;
                let curr_beat = event.sounding_start.floor_quotient(policy.beat_duration)?;
                if prev_beat != curr_beat {
                    break_reason = Some(BeamBreakReason::BeatBoundary);
                }
            }

            if let Some(reason) = break_reason {
                let scope_id = current_members[0].innermost_tuplet_id;
                groups.push(finalize_beam_group(
                    next_group_id,
                    scope_id,
                    &current_members,
                    policy,
                    Some(reason),
                ));
                next_group_id += 1;
                current_members.clear();
            }
        }

        current_members.push(event);
    }

    if !current_members.is_empty() {
        let scope_id = current_members[0].innermost_tuplet_id;
        groups.push(finalize_beam_group(
            next_group_id,
            scope_id,
            &current_members,
            policy,
            None,
        ));
    }

    Ok(groups)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeasureCapacity {
    pub measure_index: u32,
    pub numerator: u32,
    pub denominator: u32,
    pub beat_duration: RationalDuration,
    pub measure_duration: RationalDuration,
    pub occupied_duration: RationalDuration,
}

impl MeasureCapacity {
    pub fn new(
        measure_index: u32,
        numerator: u32,
        denominator: u32,
        occupied_duration: RationalDuration,
    ) -> Result<Self, TupletBeamError> {
        if numerator == 0 || denominator == 0 || !denominator.is_power_of_two() {
            return Err(TupletBeamError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        let measure_duration =
            RationalDuration::new(u128::from(numerator), u128::from(denominator))?;
        let beat_duration = RationalDuration::new(1, u128::from(denominator))?;
        if occupied_duration > measure_duration {
            return Err(TupletBeamError::MeasureOccupiedOverflow { measure_index });
        }
        Ok(Self {
            measure_index,
            numerator,
            denominator,
            beat_duration,
            measure_duration,
            occupied_duration,
        })
    }

    pub fn remaining_duration(self) -> Result<RationalDuration, TupletBeamError> {
        self.measure_duration.checked_sub(self.occupied_duration)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossBeatRecommendation {
    FitInMeasure,
    FitAcrossBeatBoundary,
    TieAcrossBarline,
    RejectOverflow,
}

impl CrossBeatRecommendation {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FitInMeasure => "小节内完整容纳",
            Self::FitAcrossBeatBoundary => "跨拍但小节内可容纳",
            Self::TieAcrossBarline => "跨小节建议延音线拆分",
            Self::RejectOverflow => "超出小节容量已拒绝",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasurePlacementReport {
    pub measure_index: u32,
    pub node_id: u64,
    pub remaining_before: RationalDuration,
    pub tuplet_sounding_duration: RationalDuration,
    pub remaining_after: RationalDuration,
    pub overflow_duration: RationalDuration,
    pub spans_beat_boundary: bool,
    pub spans_barline: bool,
    pub recommendation: CrossBeatRecommendation,
    pub diagnosis_zh: String,
}

pub fn evaluate_cross_beat_tuplet_placement(
    capacity: MeasureCapacity,
    report: &TupletTreeReport,
    reject_cross_barline: bool,
) -> Result<MeasurePlacementReport, TupletBeamError> {
    let remaining_before = capacity.remaining_duration()?;
    let start_pos = capacity.occupied_duration;
    let end_pos = start_pos.checked_add(report.total_sounding_duration)?;
    let spans_barline = report.total_sounding_duration > remaining_before;

    let (remaining_after, overflow_duration) = if spans_barline {
        let overflow = report
            .total_sounding_duration
            .checked_sub(remaining_before)?;
        (RationalDuration::zero(), overflow)
    } else {
        let after = remaining_before.checked_sub(report.total_sounding_duration)?;
        (after, RationalDuration::zero())
    };

    if spans_barline && reject_cross_barline {
        return Err(TupletBeamError::CrossBarlineTupletRejected {
            measure_index: capacity.measure_index,
            node_id: report.root_node_id,
            overflow_num: overflow_duration.numerator(),
            overflow_den: overflow_duration.denominator(),
        });
    }

    let start_beat = start_pos.floor_quotient(capacity.beat_duration)?;
    let end_minus_epsilon = if report.total_sounding_duration.is_zero() {
        start_pos
    } else {
        let end_beat = end_pos.floor_quotient(capacity.beat_duration)?;
        let exact_boundary = end_pos.checked_rem(capacity.beat_duration)?.is_zero();
        if exact_boundary && end_beat > start_beat {
            let previous_beat = end_beat - 1;
            capacity
                .beat_duration
                .checked_mul(RationalDuration::new(previous_beat, 1)?)?
        } else {
            end_pos
        }
    };
    let effective_end_beat = end_minus_epsilon.floor_quotient(capacity.beat_duration)?;
    let spans_beat_boundary = effective_end_beat > start_beat;

    let recommendation = if spans_barline {
        if reject_cross_barline {
            CrossBeatRecommendation::RejectOverflow
        } else {
            CrossBeatRecommendation::TieAcrossBarline
        }
    } else if spans_beat_boundary {
        CrossBeatRecommendation::FitAcrossBeatBoundary
    } else {
        CrossBeatRecommendation::FitInMeasure
    };

    let diagnosis_zh = match recommendation {
        CrossBeatRecommendation::FitInMeasure => format!(
            "第 {} 小节当前拍内完整容纳连音节点 {}，剩余容量 {}",
            capacity.measure_index, report.root_node_id, remaining_after
        ),
        CrossBeatRecommendation::FitAcrossBeatBoundary => format!(
            "第 {} 小节内跨拍容纳连音节点 {}，建议核查横梁拍线断连，剩余容量 {}",
            capacity.measure_index, report.root_node_id, remaining_after
        ),
        CrossBeatRecommendation::TieAcrossBarline => format!(
            "连音节点 {} 跨越第 {} 小节小节线，溢出时值 {}，建议使用延音线拆分",
            report.root_node_id, capacity.measure_index, overflow_duration
        ),
        CrossBeatRecommendation::RejectOverflow => format!(
            "连音节点 {} 超出第 {} 小节剩余容量 {}",
            report.root_node_id, capacity.measure_index, remaining_before
        ),
    };

    Ok(MeasurePlacementReport {
        measure_index: capacity.measure_index,
        node_id: report.root_node_id,
        remaining_before,
        tuplet_sounding_duration: report.total_sounding_duration,
        remaining_after,
        overflow_duration,
        spans_beat_boundary,
        spans_barline,
        recommendation,
        diagnosis_zh,
    })
}

#[cfg(test)]
mod tests;
