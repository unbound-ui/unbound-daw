use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_POSITIVE_EPS: f64 = 1e-6;
const HALF_DIVISOR: f64 = 2.0;
const WAVE_SAMPLES_PER_CYCLE: usize = 8;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalNotationMode {
    TraditionalPedAsterisk,
    HybridPedWithHook,
    PureGeometricBracket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalMarkRole {
    Press,
    Release,
    Retake,
    HalfPedalStart,
    HalfPedalEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PedalGlyphKind {
    PedText,
    CautionaryPedText,
    AsteriskText,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BracketSegmentKind {
    OpeningHook,
    FlatLine,
    RetakeNotch,
    HalfPedalWave,
    ClosingHook,
    ContinuationLeadIn,
    ContinuationTrailOut,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalEvent {
    pub event_id: u64,
    pub system_index: usize,
    pub bar_index: usize,
    pub x_sp: f64,
    pub role: PedalMarkRole,
    pub depth_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalSpan {
    pub span_id: u64,
    pub mode: PedalNotationMode,
    pub events: Vec<PedalEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemSpanBounds {
    pub system_index: usize,
    pub content_start_x_sp: f64,
    pub content_end_x_sp: f64,
    pub base_staff_bottom_y_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LowNoteObstacle {
    pub obstacle_id: u64,
    pub system_index: usize,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub lowest_y_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PedalLayoutConfig {
    pub min_clearance_below_staff_sp: f64,
    pub min_clearance_below_obstacle_sp: f64,
    pub bracket_height_sp: f64,
    pub bracket_stroke_width_sp: f64,
    pub retake_notch_half_width_sp: f64,
    pub retake_notch_depth_sp: f64,
    pub half_pedal_wave_amplitude_sp: f64,
    pub half_pedal_wave_period_sp: f64,
    pub continuation_overhang_sp: f64,
    pub ped_glyph_width_sp: f64,
    pub cautionary_ped_glyph_width_sp: f64,
    pub asterisk_glyph_width_sp: f64,
    pub min_horizontal_gap_sp: f64,
    pub reprint_cautionary_ped_on_break: bool,
    pub unify_system_baseline: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point2dSp {
    pub x_sp: f64,
    pub y_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GlyphPlacement {
    pub kind: PedalGlyphKind,
    pub text: String,
    pub x_sp: f64,
    pub baseline_y_sp: f64,
    pub width_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BracketPrimitive {
    pub kind: BracketSegmentKind,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub baseline_y_sp: f64,
    pub points: Vec<Point2dSp>,
    pub stroke_width_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PedalSpanFragment {
    pub span_id: u64,
    pub system_index: usize,
    pub fragment_index: usize,
    pub total_fragments: usize,
    pub mode: PedalNotationMode,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub baseline_y_sp: f64,
    pub open_left: bool,
    pub open_right: bool,
    pub reprinted_cautionary_ped: bool,
    pub glyphs: Vec<GlyphPlacement>,
    pub primitives: Vec<BracketPrimitive>,
    pub retake_count: usize,
    pub half_pedal_segment_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemPedalBaseline {
    pub system_index: usize,
    pub baseline_y_sp: f64,
    pub max_obstacle_y_sp: f64,
    pub shifted_by_obstacle_sp: f64,
    pub span_count: usize,
    pub fragment_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScorePedalLayout {
    pub system_baselines: BTreeMap<usize, SystemPedalBaseline>,
    pub fragments: Vec<PedalSpanFragment>,
    pub fragments_by_system: BTreeMap<usize, Vec<usize>>,
    pub checked_span_ids: BTreeSet<u64>,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PedalSpecError {
    InvalidConfig(&'static str),
    DuplicateSystemIndex(usize),
    InvalidSystemBounds(usize),
    DuplicateSpanId(u64),
    DuplicateEventId(u64),
    DuplicateObstacleId(u64),
    InvalidObstacleRange(u64),
    MissingSystemBounds(usize),
    InsufficientEvents(u64),
    InvalidFirstEventRole(u64),
    InvalidLastEventRole(u64),
    UnexpectedNestedPress(u64),
    UnexpectedEarlyRelease(u64),
    UnpairedHalfPedal(u64),
    InvalidEventCoordinate {
        span_id: u64,
        event_id: u64,
    },
    InvalidDepthRatio {
        span_id: u64,
        event_id: u64,
    },
    NonMonotonicEventOrder {
        span_id: u64,
        event_id: u64,
    },
    OverlappingPedalSpans {
        system_index: usize,
        left_span_id: u64,
        right_span_id: u64,
    },
}

impl fmt::Display for PedalSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(field) => write!(f, "踏板排版配置参数无效：{}", field),
            Self::DuplicateSystemIndex(idx) => write!(f, "重复的谱表行索引：{}", idx),
            Self::InvalidSystemBounds(idx) => write!(f, "谱表行边界坐标无效：{}", idx),
            Self::DuplicateSpanId(id) => write!(f, "重复的踏板跨度编号：{}", id),
            Self::DuplicateEventId(id) => write!(f, "重复的踏板事件编号：{}", id),
            Self::DuplicateObstacleId(id) => write!(f, "重复的低音障碍物编号：{}", id),
            Self::InvalidObstacleRange(id) => write!(f, "低音障碍物坐标范围无效：{}", id),
            Self::MissingSystemBounds(idx) => write!(f, "缺少谱表行边界定义：{}", idx),
            Self::InsufficientEvents(id) => {
                write!(f, "踏板跨度事件数量不足（至少需要踩下与松开）：{}", id)
            }
            Self::InvalidFirstEventRole(id) => write!(f, "踏板跨度首个事件必须为踩下记号：{}", id),
            Self::InvalidLastEventRole(id) => write!(f, "踏板跨度末个事件必须为松开记号：{}", id),
            Self::UnexpectedNestedPress(id) => {
                write!(f, "踏板跨度内存在重复嵌套的踩下事件：{}", id)
            }
            Self::UnexpectedEarlyRelease(id) => write!(f, "踏板跨度在末位之前出现松开事件：{}", id),
            Self::UnpairedHalfPedal(id) => write!(f, "踏板跨度半踏波浪段起止点未成对闭合：{}", id),
            Self::InvalidEventCoordinate { span_id, event_id } => {
                write!(
                    f,
                    "踏板事件横坐标无效（跨度 {}，事件 {}）",
                    span_id, event_id
                )
            }
            Self::InvalidDepthRatio { span_id, event_id } => {
                write!(
                    f,
                    "踏板深度比例超出 0.0..=1.0（跨度 {}，事件 {}）",
                    span_id, event_id
                )
            }
            Self::NonMonotonicEventOrder { span_id, event_id } => {
                write!(
                    f,
                    "踏板事件未按谱表行与横坐标单调递增（跨度 {}，事件 {}）",
                    span_id, event_id
                )
            }
            Self::OverlappingPedalSpans {
                system_index,
                left_span_id,
                right_span_id,
            } => write!(
                f,
                "同一谱表行 {} 上踏板跨度 {} 与 {} 水平重叠或间距不足",
                system_index, left_span_id, right_span_id
            ),
        }
    }
}

impl Error for PedalSpecError {}

#[derive(Debug, Clone, PartialEq)]
struct SystemSlice {
    span_id: u64,
    mode: PedalNotationMode,
    system_index: usize,
    fragment_index: usize,
    total_fragments: usize,
    start_x_sp: f64,
    end_x_sp: f64,
    open_left: bool,
    open_right: bool,
    reprinted_cautionary_ped: bool,
    events: Vec<PedalEvent>,
}

pub fn default_pedal_layout_config() -> PedalLayoutConfig {
    PedalLayoutConfig {
        min_clearance_below_staff_sp: 2.25,
        min_clearance_below_obstacle_sp: 0.90,
        bracket_height_sp: 1.00,
        bracket_stroke_width_sp: 0.14,
        retake_notch_half_width_sp: 0.45,
        retake_notch_depth_sp: 0.95,
        half_pedal_wave_amplitude_sp: 0.22,
        half_pedal_wave_period_sp: 1.20,
        continuation_overhang_sp: 0.45,
        ped_glyph_width_sp: 2.20,
        cautionary_ped_glyph_width_sp: 2.90,
        asterisk_glyph_width_sp: 1.05,
        min_horizontal_gap_sp: 0.40,
        reprint_cautionary_ped_on_break: true,
        unify_system_baseline: true,
    }
}

pub fn validate_pedal_config(config: &PedalLayoutConfig) -> Result<(), PedalSpecError> {
    if !is_positive_finite(config.min_clearance_below_staff_sp) {
        return Err(PedalSpecError::InvalidConfig("谱表下方最小净距必须为正数"));
    }
    if !is_non_negative_finite(config.min_clearance_below_obstacle_sp) {
        return Err(PedalSpecError::InvalidConfig(
            "障碍物下方最小净距不能为负数",
        ));
    }
    if !is_positive_finite(config.bracket_height_sp) {
        return Err(PedalSpecError::InvalidConfig("踏板折角高度必须为正数"));
    }
    if !is_positive_finite(config.bracket_stroke_width_sp) {
        return Err(PedalSpecError::InvalidConfig("踏板线条粗细必须为正数"));
    }
    if !is_positive_finite(config.retake_notch_half_width_sp) {
        return Err(PedalSpecError::InvalidConfig("换踏板切口半宽必须为正数"));
    }
    if !is_positive_finite(config.retake_notch_depth_sp) {
        return Err(PedalSpecError::InvalidConfig("换踏板切口深度必须为正数"));
    }
    if !is_positive_finite(config.half_pedal_wave_amplitude_sp) {
        return Err(PedalSpecError::InvalidConfig("半踏波浪振幅必须为正数"));
    }
    if !is_positive_finite(config.half_pedal_wave_period_sp) {
        return Err(PedalSpecError::InvalidConfig("半踏波浪周期必须为正数"));
    }
    if !is_non_negative_finite(config.continuation_overhang_sp) {
        return Err(PedalSpecError::InvalidConfig("跨行续接外延长度不能为负数"));
    }
    if !is_positive_finite(config.ped_glyph_width_sp) {
        return Err(PedalSpecError::InvalidConfig(
            "传统 Ped. 字形宽度必须为正数",
        ));
    }
    if !is_positive_finite(config.cautionary_ped_glyph_width_sp) {
        return Err(PedalSpecError::InvalidConfig(
            "重印 (Ped.) 字形宽度必须为正数",
        ));
    }
    if !is_positive_finite(config.asterisk_glyph_width_sp) {
        return Err(PedalSpecError::InvalidConfig("释放 * 字形宽度必须为正数"));
    }
    if !is_non_negative_finite(config.min_horizontal_gap_sp) {
        return Err(PedalSpecError::InvalidConfig(
            "相邻踏板最小水平间隙不能为负数",
        ));
    }
    Ok(())
}

pub fn build_score_pedal_layout(
    systems: &[SystemSpanBounds],
    spans: &[PedalSpan],
    obstacles: &[LowNoteObstacle],
    config: &PedalLayoutConfig,
) -> Result<ScorePedalLayout, PedalSpecError> {
    validate_pedal_config(config)?;
    let system_map = build_system_map(systems)?;
    validate_obstacles(obstacles, &system_map)?;
    let checked_span_ids = validate_spans(spans, &system_map)?;

    let mut ordered_spans: Vec<&PedalSpan> = spans.iter().collect();
    ordered_spans.sort_by_key(|span| span.span_id);

    let mut all_slices: Vec<SystemSlice> = Vec::new();
    for span in ordered_spans {
        let mut slices = split_span_into_slices(span, &system_map, config)?;
        all_slices.append(&mut slices);
    }

    check_same_system_overlaps(&all_slices, config.min_horizontal_gap_sp)?;

    let system_baselines = compute_system_baselines(&system_map, &all_slices, obstacles, config);

    all_slices.sort_by(|a, b| {
        a.system_index
            .cmp(&b.system_index)
            .then_with(|| cmp_f64(a.start_x_sp, b.start_x_sp))
            .then_with(|| a.span_id.cmp(&b.span_id))
            .then_with(|| a.fragment_index.cmp(&b.fragment_index))
    });

    let mut fragments: Vec<PedalSpanFragment> = Vec::with_capacity(all_slices.len());
    let mut fragments_by_system: BTreeMap<usize, Vec<usize>> = BTreeMap::new();

    for slice in &all_slices {
        let baseline_y_sp = match system_baselines.get(&slice.system_index) {
            Some(entry) => {
                if config.unify_system_baseline {
                    entry.baseline_y_sp
                } else {
                    compute_local_slice_baseline(slice, &system_map, obstacles, config)
                }
            }
            None => return Err(PedalSpecError::MissingSystemBounds(slice.system_index)),
        };

        let fragment = materialize_fragment(slice, baseline_y_sp, config);
        let idx = fragments.len();
        fragments_by_system
            .entry(slice.system_index)
            .or_default()
            .push(idx);
        fragments.push(fragment);
    }

    let fingerprint = compute_layout_fingerprint(&system_baselines, &fragments);

    Ok(ScorePedalLayout {
        system_baselines,
        fragments,
        fragments_by_system,
        checked_span_ids,
        fingerprint,
    })
}

fn build_system_map(
    systems: &[SystemSpanBounds],
) -> Result<BTreeMap<usize, SystemSpanBounds>, PedalSpecError> {
    let mut map: BTreeMap<usize, SystemSpanBounds> = BTreeMap::new();
    for sys in systems {
        if map.contains_key(&sys.system_index) {
            return Err(PedalSpecError::DuplicateSystemIndex(sys.system_index));
        }
        if !sys.content_start_x_sp.is_finite()
            || !sys.content_end_x_sp.is_finite()
            || !sys.base_staff_bottom_y_sp.is_finite()
            || sys.content_end_x_sp <= sys.content_start_x_sp + MIN_POSITIVE_EPS
        {
            return Err(PedalSpecError::InvalidSystemBounds(sys.system_index));
        }
        map.insert(sys.system_index, *sys);
    }
    Ok(map)
}

fn validate_obstacles(
    obstacles: &[LowNoteObstacle],
    system_map: &BTreeMap<usize, SystemSpanBounds>,
) -> Result<(), PedalSpecError> {
    let mut seen_ids: BTreeSet<u64> = BTreeSet::new();
    for obs in obstacles {
        if !seen_ids.insert(obs.obstacle_id) {
            return Err(PedalSpecError::DuplicateObstacleId(obs.obstacle_id));
        }
        if !system_map.contains_key(&obs.system_index) {
            return Err(PedalSpecError::MissingSystemBounds(obs.system_index));
        }
        if !obs.start_x_sp.is_finite()
            || !obs.end_x_sp.is_finite()
            || !obs.lowest_y_sp.is_finite()
            || obs.end_x_sp < obs.start_x_sp
        {
            return Err(PedalSpecError::InvalidObstacleRange(obs.obstacle_id));
        }
    }
    Ok(())
}

fn validate_spans(
    spans: &[PedalSpan],
    system_map: &BTreeMap<usize, SystemSpanBounds>,
) -> Result<BTreeSet<u64>, PedalSpecError> {
    let mut seen_span_ids: BTreeSet<u64> = BTreeSet::new();
    let mut seen_event_ids: BTreeSet<u64> = BTreeSet::new();

    for span in spans {
        if !seen_span_ids.insert(span.span_id) {
            return Err(PedalSpecError::DuplicateSpanId(span.span_id));
        }
        if span.events.len() < 2 {
            return Err(PedalSpecError::InsufficientEvents(span.span_id));
        }

        let last_idx = span.events.len() - 1;
        let mut in_half_pedal = false;
        let mut prev_system: Option<usize> = None;
        let mut prev_x: f64 = 0.0;

        for (idx, ev) in span.events.iter().enumerate() {
            if !seen_event_ids.insert(ev.event_id) {
                return Err(PedalSpecError::DuplicateEventId(ev.event_id));
            }
            let sys = match system_map.get(&ev.system_index) {
                Some(bounds) => bounds,
                None => return Err(PedalSpecError::MissingSystemBounds(ev.system_index)),
            };
            if !ev.x_sp.is_finite()
                || ev.x_sp < sys.content_start_x_sp - MIN_POSITIVE_EPS
                || ev.x_sp > sys.content_end_x_sp + MIN_POSITIVE_EPS
            {
                return Err(PedalSpecError::InvalidEventCoordinate {
                    span_id: span.span_id,
                    event_id: ev.event_id,
                });
            }
            if !ev.depth_ratio.is_finite() || ev.depth_ratio < 0.0 || ev.depth_ratio > 1.0 {
                return Err(PedalSpecError::InvalidDepthRatio {
                    span_id: span.span_id,
                    event_id: ev.event_id,
                });
            }
            if let Some(p_sys) = prev_system {
                if ev.system_index < p_sys {
                    return Err(PedalSpecError::NonMonotonicEventOrder {
                        span_id: span.span_id,
                        event_id: ev.event_id,
                    });
                }
                if ev.system_index == p_sys && ev.x_sp <= prev_x + MIN_POSITIVE_EPS {
                    return Err(PedalSpecError::NonMonotonicEventOrder {
                        span_id: span.span_id,
                        event_id: ev.event_id,
                    });
                }
            }
            prev_system = Some(ev.system_index);
            prev_x = ev.x_sp;

            if idx == 0 && ev.role != PedalMarkRole::Press {
                return Err(PedalSpecError::InvalidFirstEventRole(span.span_id));
            }
            if idx == last_idx && ev.role != PedalMarkRole::Release {
                return Err(PedalSpecError::InvalidLastEventRole(span.span_id));
            }
            if idx > 0 && ev.role == PedalMarkRole::Press {
                return Err(PedalSpecError::UnexpectedNestedPress(span.span_id));
            }
            if idx < last_idx && ev.role == PedalMarkRole::Release {
                return Err(PedalSpecError::UnexpectedEarlyRelease(span.span_id));
            }

            match ev.role {
                PedalMarkRole::HalfPedalStart => {
                    if in_half_pedal {
                        return Err(PedalSpecError::UnpairedHalfPedal(span.span_id));
                    }
                    in_half_pedal = true;
                }
                PedalMarkRole::HalfPedalEnd => {
                    if !in_half_pedal {
                        return Err(PedalSpecError::UnpairedHalfPedal(span.span_id));
                    }
                    in_half_pedal = false;
                }
                PedalMarkRole::Retake => {
                    if in_half_pedal {
                        return Err(PedalSpecError::UnpairedHalfPedal(span.span_id));
                    }
                }
                PedalMarkRole::Press | PedalMarkRole::Release => {}
            }
        }

        if in_half_pedal {
            return Err(PedalSpecError::UnpairedHalfPedal(span.span_id));
        }
    }

    Ok(seen_span_ids)
}

fn split_span_into_slices(
    span: &PedalSpan,
    system_map: &BTreeMap<usize, SystemSpanBounds>,
    config: &PedalLayoutConfig,
) -> Result<Vec<SystemSlice>, PedalSpecError> {
    let first_event = match span.events.first() {
        Some(ev) => ev,
        None => return Err(PedalSpecError::InsufficientEvents(span.span_id)),
    };
    let last_event = match span.events.last() {
        Some(ev) => ev,
        None => return Err(PedalSpecError::InsufficientEvents(span.span_id)),
    };

    let start_sys = first_event.system_index;
    let end_sys = last_event.system_index;

    let mut events_by_sys: BTreeMap<usize, Vec<PedalEvent>> = BTreeMap::new();
    for ev in &span.events {
        events_by_sys
            .entry(ev.system_index)
            .or_default()
            .push(ev.clone());
    }

    let mut system_chain: Vec<usize> = Vec::new();
    for (&sys_idx, _) in system_map.range(start_sys..=end_sys) {
        system_chain.push(sys_idx);
    }

    if system_chain.is_empty() {
        return Err(PedalSpecError::MissingSystemBounds(start_sys));
    }

    let total_fragments = system_chain.len();
    let mut slices: Vec<SystemSlice> = Vec::with_capacity(total_fragments);

    for (frag_idx, sys_idx) in system_chain.into_iter().enumerate() {
        let sys_bounds = match system_map.get(&sys_idx) {
            Some(bounds) => bounds,
            None => return Err(PedalSpecError::MissingSystemBounds(sys_idx)),
        };

        let open_left = frag_idx > 0;
        let open_right = frag_idx + 1 < total_fragments;

        let start_x_sp = if open_left {
            sys_bounds.content_start_x_sp
        } else {
            first_event.x_sp
        };

        let end_x_sp = if open_right {
            sys_bounds.content_end_x_sp + config.continuation_overhang_sp
        } else {
            last_event.x_sp
        };

        let reprinted_cautionary_ped = open_left
            && config.reprint_cautionary_ped_on_break
            && matches!(
                span.mode,
                PedalNotationMode::TraditionalPedAsterisk | PedalNotationMode::HybridPedWithHook
            );

        let local_events = events_by_sys.remove(&sys_idx).unwrap_or_default();

        slices.push(SystemSlice {
            span_id: span.span_id,
            mode: span.mode,
            system_index: sys_idx,
            fragment_index: frag_idx,
            total_fragments,
            start_x_sp,
            end_x_sp,
            open_left,
            open_right,
            reprinted_cautionary_ped,
            events: local_events,
        });
    }

    Ok(slices)
}

fn check_same_system_overlaps(
    slices: &[SystemSlice],
    min_gap_sp: f64,
) -> Result<(), PedalSpecError> {
    let mut by_system: BTreeMap<usize, Vec<&SystemSlice>> = BTreeMap::new();
    for slice in slices {
        by_system.entry(slice.system_index).or_default().push(slice);
    }

    for (sys_idx, mut list) in by_system {
        list.sort_by(|a, b| {
            cmp_f64(a.start_x_sp, b.start_x_sp).then_with(|| a.span_id.cmp(&b.span_id))
        });

        for pair in list.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if left.end_x_sp + min_gap_sp > right.start_x_sp + MIN_POSITIVE_EPS {
                return Err(PedalSpecError::OverlappingPedalSpans {
                    system_index: sys_idx,
                    left_span_id: left.span_id,
                    right_span_id: right.span_id,
                });
            }
        }
    }

    Ok(())
}

fn compute_system_baselines(
    system_map: &BTreeMap<usize, SystemSpanBounds>,
    slices: &[SystemSlice],
    obstacles: &[LowNoteObstacle],
    config: &PedalLayoutConfig,
) -> BTreeMap<usize, SystemPedalBaseline> {
    let mut slices_by_sys: BTreeMap<usize, Vec<&SystemSlice>> = BTreeMap::new();
    for slice in slices {
        slices_by_sys
            .entry(slice.system_index)
            .or_default()
            .push(slice);
    }

    let mut obs_by_sys: BTreeMap<usize, Vec<&LowNoteObstacle>> = BTreeMap::new();
    for obs in obstacles {
        obs_by_sys.entry(obs.system_index).or_default().push(obs);
    }

    let mut result: BTreeMap<usize, SystemPedalBaseline> = BTreeMap::new();
    for (&sys_idx, sys_bounds) in system_map {
        let default_baseline =
            sys_bounds.base_staff_bottom_y_sp + config.min_clearance_below_staff_sp;
        let sys_slices = slices_by_sys
            .get(&sys_idx)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let sys_obs = obs_by_sys.get(&sys_idx).map(Vec::as_slice).unwrap_or(&[]);

        let mut max_obstacle_y = sys_bounds.base_staff_bottom_y_sp;
        let mut required_baseline = default_baseline;
        let mut unique_spans: BTreeSet<u64> = BTreeSet::new();

        for slice in sys_slices {
            unique_spans.insert(slice.span_id);
            for obs in sys_obs {
                if intervals_overlap(
                    slice.start_x_sp,
                    slice.end_x_sp,
                    obs.start_x_sp,
                    obs.end_x_sp,
                ) {
                    if obs.lowest_y_sp > max_obstacle_y {
                        max_obstacle_y = obs.lowest_y_sp;
                    }
                    let obs_baseline = obs.lowest_y_sp
                        + config.min_clearance_below_obstacle_sp
                        + config.bracket_height_sp;
                    if obs_baseline > required_baseline {
                        required_baseline = obs_baseline;
                    }
                }
            }
        }

        let shifted = (required_baseline - default_baseline).max(0.0);
        result.insert(
            sys_idx,
            SystemPedalBaseline {
                system_index: sys_idx,
                baseline_y_sp: required_baseline,
                max_obstacle_y_sp: max_obstacle_y,
                shifted_by_obstacle_sp: shifted,
                span_count: unique_spans.len(),
                fragment_count: sys_slices.len(),
            },
        );
    }

    result
}

fn compute_local_slice_baseline(
    slice: &SystemSlice,
    system_map: &BTreeMap<usize, SystemSpanBounds>,
    obstacles: &[LowNoteObstacle],
    config: &PedalLayoutConfig,
) -> f64 {
    let base_y = match system_map.get(&slice.system_index) {
        Some(sys) => sys.base_staff_bottom_y_sp + config.min_clearance_below_staff_sp,
        None => config.min_clearance_below_staff_sp,
    };
    let mut required = base_y;
    for obs in obstacles {
        if obs.system_index == slice.system_index
            && intervals_overlap(
                slice.start_x_sp,
                slice.end_x_sp,
                obs.start_x_sp,
                obs.end_x_sp,
            )
        {
            let candidate =
                obs.lowest_y_sp + config.min_clearance_below_obstacle_sp + config.bracket_height_sp;
            if candidate > required {
                required = candidate;
            }
        }
    }
    required
}

fn materialize_fragment(
    slice: &SystemSlice,
    baseline_y_sp: f64,
    config: &PedalLayoutConfig,
) -> PedalSpanFragment {
    let mut glyphs: Vec<GlyphPlacement> = Vec::new();
    let mut primitives: Vec<BracketPrimitive> = Vec::new();
    let mut retake_count: usize = 0;
    let mut half_pedal_segment_count: usize = 0;

    let top_y_sp = baseline_y_sp - config.bracket_height_sp;
    let stroke_w = config.bracket_stroke_width_sp;

    if slice.open_left {
        if slice.reprinted_cautionary_ped {
            glyphs.push(GlyphPlacement {
                kind: PedalGlyphKind::CautionaryPedText,
                text: String::from("(Ped.)"),
                x_sp: slice.start_x_sp,
                baseline_y_sp,
                width_sp: config.cautionary_ped_glyph_width_sp,
            });
        }
        if slice.mode != PedalNotationMode::TraditionalPedAsterisk {
            let lead_start = if slice.reprinted_cautionary_ped {
                (slice.start_x_sp + config.cautionary_ped_glyph_width_sp).min(slice.end_x_sp)
            } else {
                slice.start_x_sp
            };
            primitives.push(BracketPrimitive {
                kind: BracketSegmentKind::ContinuationLeadIn,
                start_x_sp: lead_start,
                end_x_sp: lead_start,
                baseline_y_sp,
                points: vec![Point2dSp {
                    x_sp: lead_start,
                    y_sp: baseline_y_sp,
                }],
                stroke_width_sp: stroke_w,
            });
        }
    }

    match slice.mode {
        PedalNotationMode::TraditionalPedAsterisk => {
            for ev in &slice.events {
                match ev.role {
                    PedalMarkRole::Press => {
                        glyphs.push(GlyphPlacement {
                            kind: PedalGlyphKind::PedText,
                            text: String::from("Ped."),
                            x_sp: ev.x_sp,
                            baseline_y_sp,
                            width_sp: config.ped_glyph_width_sp,
                        });
                    }
                    PedalMarkRole::Retake => {
                        retake_count += 1;
                        glyphs.push(GlyphPlacement {
                            kind: PedalGlyphKind::AsteriskText,
                            text: String::from("*"),
                            x_sp: ev.x_sp - config.asterisk_glyph_width_sp * HALF_DIVISOR,
                            baseline_y_sp,
                            width_sp: config.asterisk_glyph_width_sp,
                        });
                        glyphs.push(GlyphPlacement {
                            kind: PedalGlyphKind::PedText,
                            text: String::from("Ped."),
                            x_sp: ev.x_sp + config.asterisk_glyph_width_sp * HALF_DIVISOR,
                            baseline_y_sp,
                            width_sp: config.ped_glyph_width_sp,
                        });
                    }
                    PedalMarkRole::Release => {
                        glyphs.push(GlyphPlacement {
                            kind: PedalGlyphKind::AsteriskText,
                            text: String::from("*"),
                            x_sp: ev.x_sp,
                            baseline_y_sp,
                            width_sp: config.asterisk_glyph_width_sp,
                        });
                    }
                    PedalMarkRole::HalfPedalStart => {
                        half_pedal_segment_count += 1;
                    }
                    PedalMarkRole::HalfPedalEnd => {}
                }
            }
        }
        PedalNotationMode::HybridPedWithHook | PedalNotationMode::PureGeometricBracket => {
            let mut cursor_x = if slice.open_left {
                if slice.reprinted_cautionary_ped {
                    (slice.start_x_sp + config.cautionary_ped_glyph_width_sp).min(slice.end_x_sp)
                } else {
                    slice.start_x_sp
                }
            } else if slice.mode == PedalNotationMode::HybridPedWithHook {
                glyphs.push(GlyphPlacement {
                    kind: PedalGlyphKind::PedText,
                    text: String::from("Ped."),
                    x_sp: slice.start_x_sp,
                    baseline_y_sp,
                    width_sp: config.ped_glyph_width_sp,
                });
                (slice.start_x_sp + config.ped_glyph_width_sp).min(slice.end_x_sp)
            } else {
                primitives.push(BracketPrimitive {
                    kind: BracketSegmentKind::OpeningHook,
                    start_x_sp: slice.start_x_sp,
                    end_x_sp: slice.start_x_sp,
                    baseline_y_sp,
                    points: vec![
                        Point2dSp {
                            x_sp: slice.start_x_sp,
                            y_sp: top_y_sp,
                        },
                        Point2dSp {
                            x_sp: slice.start_x_sp,
                            y_sp: baseline_y_sp,
                        },
                    ],
                    stroke_width_sp: stroke_w,
                });
                slice.start_x_sp
            };

            let mut half_pedal_active_start: Option<f64> = None;

            for ev in &slice.events {
                match ev.role {
                    PedalMarkRole::Press => {}
                    PedalMarkRole::Retake => {
                        retake_count += 1;
                        let notch_left =
                            (ev.x_sp - config.retake_notch_half_width_sp).max(cursor_x);
                        let notch_right =
                            (ev.x_sp + config.retake_notch_half_width_sp).min(slice.end_x_sp);
                        if notch_left > cursor_x + MIN_POSITIVE_EPS {
                            primitives.push(build_flat_line(
                                cursor_x,
                                notch_left,
                                baseline_y_sp,
                                stroke_w,
                            ));
                        }
                        let apex_y = baseline_y_sp - config.retake_notch_depth_sp;
                        primitives.push(BracketPrimitive {
                            kind: BracketSegmentKind::RetakeNotch,
                            start_x_sp: notch_left,
                            end_x_sp: notch_right,
                            baseline_y_sp,
                            points: vec![
                                Point2dSp {
                                    x_sp: notch_left,
                                    y_sp: baseline_y_sp,
                                },
                                Point2dSp {
                                    x_sp: ev.x_sp,
                                    y_sp: apex_y,
                                },
                                Point2dSp {
                                    x_sp: notch_right,
                                    y_sp: baseline_y_sp,
                                },
                            ],
                            stroke_width_sp: stroke_w,
                        });
                        cursor_x = notch_right;
                    }
                    PedalMarkRole::HalfPedalStart => {
                        if ev.x_sp > cursor_x + MIN_POSITIVE_EPS {
                            primitives.push(build_flat_line(
                                cursor_x,
                                ev.x_sp,
                                baseline_y_sp,
                                stroke_w,
                            ));
                        }
                        cursor_x = ev.x_sp;
                        half_pedal_active_start = Some(ev.x_sp);
                    }
                    PedalMarkRole::HalfPedalEnd => {
                        let wave_start = half_pedal_active_start.unwrap_or(cursor_x);
                        if ev.x_sp > wave_start + MIN_POSITIVE_EPS {
                            half_pedal_segment_count += 1;
                            primitives.push(build_half_pedal_wave(
                                wave_start,
                                ev.x_sp,
                                baseline_y_sp,
                                config.half_pedal_wave_amplitude_sp,
                                config.half_pedal_wave_period_sp,
                                stroke_w,
                            ));
                        }
                        cursor_x = ev.x_sp;
                        half_pedal_active_start = None;
                    }
                    PedalMarkRole::Release => {
                        if let Some(wave_start) = half_pedal_active_start.take()
                            && ev.x_sp > wave_start + MIN_POSITIVE_EPS
                        {
                            half_pedal_segment_count += 1;
                            primitives.push(build_half_pedal_wave(
                                wave_start,
                                ev.x_sp,
                                baseline_y_sp,
                                config.half_pedal_wave_amplitude_sp,
                                config.half_pedal_wave_period_sp,
                                stroke_w,
                            ));
                            cursor_x = ev.x_sp;
                        } else if ev.x_sp > cursor_x + MIN_POSITIVE_EPS {
                            primitives.push(build_flat_line(
                                cursor_x,
                                ev.x_sp,
                                baseline_y_sp,
                                stroke_w,
                            ));
                            cursor_x = ev.x_sp;
                        }
                        primitives.push(BracketPrimitive {
                            kind: BracketSegmentKind::ClosingHook,
                            start_x_sp: ev.x_sp,
                            end_x_sp: ev.x_sp,
                            baseline_y_sp,
                            points: vec![
                                Point2dSp {
                                    x_sp: ev.x_sp,
                                    y_sp: baseline_y_sp,
                                },
                                Point2dSp {
                                    x_sp: ev.x_sp,
                                    y_sp: top_y_sp,
                                },
                            ],
                            stroke_width_sp: stroke_w,
                        });
                    }
                }
            }

            if slice.open_right {
                if slice.end_x_sp > cursor_x + MIN_POSITIVE_EPS {
                    primitives.push(BracketPrimitive {
                        kind: BracketSegmentKind::ContinuationTrailOut,
                        start_x_sp: cursor_x,
                        end_x_sp: slice.end_x_sp,
                        baseline_y_sp,
                        points: vec![
                            Point2dSp {
                                x_sp: cursor_x,
                                y_sp: baseline_y_sp,
                            },
                            Point2dSp {
                                x_sp: slice.end_x_sp,
                                y_sp: baseline_y_sp,
                            },
                        ],
                        stroke_width_sp: stroke_w,
                    });
                }
            }
        }
    }

    PedalSpanFragment {
        span_id: slice.span_id,
        system_index: slice.system_index,
        fragment_index: slice.fragment_index,
        total_fragments: slice.total_fragments,
        mode: slice.mode,
        start_x_sp: slice.start_x_sp,
        end_x_sp: slice.end_x_sp,
        baseline_y_sp,
        open_left: slice.open_left,
        open_right: slice.open_right,
        reprinted_cautionary_ped: slice.reprinted_cautionary_ped,
        glyphs,
        primitives,
        retake_count,
        half_pedal_segment_count,
    }
}

fn build_flat_line(
    start_x_sp: f64,
    end_x_sp: f64,
    baseline_y_sp: f64,
    stroke_width_sp: f64,
) -> BracketPrimitive {
    BracketPrimitive {
        kind: BracketSegmentKind::FlatLine,
        start_x_sp,
        end_x_sp,
        baseline_y_sp,
        points: vec![
            Point2dSp {
                x_sp: start_x_sp,
                y_sp: baseline_y_sp,
            },
            Point2dSp {
                x_sp: end_x_sp,
                y_sp: baseline_y_sp,
            },
        ],
        stroke_width_sp,
    }
}

fn build_half_pedal_wave(
    start_x_sp: f64,
    end_x_sp: f64,
    baseline_y_sp: f64,
    amplitude_sp: f64,
    period_sp: f64,
    stroke_width_sp: f64,
) -> BracketPrimitive {
    let span_len = (end_x_sp - start_x_sp).max(MIN_POSITIVE_EPS);
    let cycles = (span_len / period_sp).max(1.0);
    let steps = (cycles * WAVE_SAMPLES_PER_CYCLE as f64).ceil() as usize;
    let total_steps = steps.max(4);
    let mut points: Vec<Point2dSp> = Vec::with_capacity(total_steps + 1);
    for i in 0..=total_steps {
        let t = i as f64 / total_steps as f64;
        let x_sp = start_x_sp + span_len * t;
        let phase = t * cycles * std::f64::consts::TAU;
        let y_sp = baseline_y_sp - phase.sin() * amplitude_sp;
        points.push(Point2dSp { x_sp, y_sp });
    }
    BracketPrimitive {
        kind: BracketSegmentKind::HalfPedalWave,
        start_x_sp,
        end_x_sp,
        baseline_y_sp,
        points,
        stroke_width_sp,
    }
}

fn compute_layout_fingerprint(
    baselines: &BTreeMap<usize, SystemPedalBaseline>,
    fragments: &[PedalSpanFragment],
) -> String {
    let mut hash = FNV_OFFSET_BASIS;
    for (sys_idx, entry) in baselines {
        hash = fnv_mix_u64(hash, *sys_idx as u64);
        hash = fnv_mix_f64(hash, entry.baseline_y_sp);
        hash = fnv_mix_f64(hash, entry.shifted_by_obstacle_sp);
        hash = fnv_mix_u64(hash, entry.fragment_count as u64);
    }
    for frag in fragments {
        hash = fnv_mix_u64(hash, frag.span_id);
        hash = fnv_mix_u64(hash, frag.system_index as u64);
        hash = fnv_mix_u64(hash, frag.fragment_index as u64);
        hash = fnv_mix_u64(hash, frag.total_fragments as u64);
        hash = fnv_mix_u64(hash, mode_code(frag.mode));
        hash = fnv_mix_f64(hash, frag.start_x_sp);
        hash = fnv_mix_f64(hash, frag.end_x_sp);
        hash = fnv_mix_f64(hash, frag.baseline_y_sp);
        hash = fnv_mix_u64(hash, u64::from(frag.open_left));
        hash = fnv_mix_u64(hash, u64::from(frag.open_right));
        hash = fnv_mix_u64(hash, u64::from(frag.reprinted_cautionary_ped));
        hash = fnv_mix_u64(hash, frag.glyphs.len() as u64);
        hash = fnv_mix_u64(hash, frag.primitives.len() as u64);
        hash = fnv_mix_u64(hash, frag.retake_count as u64);
        hash = fnv_mix_u64(hash, frag.half_pedal_segment_count as u64);
    }
    format!("score-pedal-v1:{:016x}", hash)
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_mix_f64(hash: u64, value: f64) -> u64 {
    let quantized = (value * 10000.0).round() as i64;
    fnv_mix_u64(hash, quantized as u64)
}

fn mode_code(mode: PedalNotationMode) -> u64 {
    match mode {
        PedalNotationMode::TraditionalPedAsterisk => 1,
        PedalNotationMode::HybridPedWithHook => 2,
        PedalNotationMode::PureGeometricBracket => 3,
    }
}

fn intervals_overlap(a_start: f64, a_end: f64, b_start: f64, b_end: f64) -> bool {
    a_start <= b_end + MIN_POSITIVE_EPS && b_start <= a_end + MIN_POSITIVE_EPS
}

fn is_positive_finite(value: f64) -> bool {
    value.is_finite() && value > 0.0
}

fn is_non_negative_finite(value: f64) -> bool {
    value.is_finite() && value >= 0.0
}

fn cmp_f64(a: f64, b: f64) -> std::cmp::Ordering {
    a.total_cmp(&b)
}

#[cfg(test)]
mod tests;
