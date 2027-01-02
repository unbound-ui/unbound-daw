use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_PPQ: u32 = 19200;
const DEFAULT_PPQ: u32 = 960;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const SNAPSHOT_HEADER: &str = "MAGNETIC_GRID_TRIPLET_SNAP_V1";

#[derive(Debug, Clone, PartialEq)]
pub enum SnapSpecError {
    InvalidPpq(u32),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidPixelScale(f64),
    InvalidThreshold {
        field: &'static str,
        value: f64,
    },
    InvalidHysteresisOrder {
        enter_px: f64,
        release_px: f64,
    },
    InvalidViewportRange {
        start_tick: i64,
        end_tick: i64,
    },
    InvalidPointerValue(f64),
    InvalidRadiusMultiplier {
        kind: MagneticTargetKind,
        value: f64,
    },
    InvalidStrengthPct(f64),
    InvalidEscapeVelocity(f64),
    InvalidTargetId(String),
    DuplicateTargetId(String),
    InvalidTargetSpan {
        id: String,
        start_tick: i64,
        end_tick: i64,
    },
    InvalidGridFactor(u32),
    InvalidSnapshotFormat(String),
    SnapshotChecksumMismatch {
        target_sum: u64,
        actual_sum: u64,
    },
    ArithmeticOverflow(&'static str),
}

impl fmt::Display for SnapSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => {
                write!(
                    f,
                    "无效的每四分音符脉冲数：{ppq}，合法范围为 24 至 {MAX_PPQ}"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(f, "无效的拍号：{numerator}/{denominator}"),
            Self::InvalidPixelScale(scale) => {
                write!(f, "无效的像素缩放比例：{scale}，必须为有限正数")
            }
            Self::InvalidThreshold { field, value } => {
                write!(f, "无效的阈值参数 {field}：{value}，必须为有限非负数")
            }
            Self::InvalidHysteresisOrder {
                enter_px,
                release_px,
            } => write!(
                f,
                "迟滞阈值顺序非法：脱离阈值 ({release_px}px) 不得小于进入阈值 ({enter_px}px)"
            ),
            Self::InvalidViewportRange {
                start_tick,
                end_tick,
            } => write!(f, "视口时间范围非法：起点 {start_tick} 大于终点 {end_tick}"),
            Self::InvalidPointerValue(value) => {
                write!(f, "指针坐标非法：{value}，必须为有限数值")
            }
            Self::InvalidRadiusMultiplier { kind, value } => {
                write!(f, "目标类型 {} 的半径倍率非法：{value}", kind.label_zh())
            }
            Self::InvalidStrengthPct(value) => {
                write!(f, "磁性吸附强度非法：{value}，合法范围为 0.0 至 100.0")
            }
            Self::InvalidEscapeVelocity(value) => {
                write!(f, "脱离速度阈值非法：{value}，必须为有限正数")
            }
            Self::InvalidTargetId(id) => write!(f, "磁性目标标识非法：'{id}' 不可为空或包含分隔符"),
            Self::DuplicateTargetId(id) => write!(f, "磁性目标标识重复：'{id}'"),
            Self::InvalidTargetSpan {
                id,
                start_tick,
                end_tick,
            } => write!(f, "磁性目标 '{id}' 区间非法：[{start_tick}, {end_tick}]"),
            Self::InvalidGridFactor(factor) => {
                write!(f, "网格细分倍率非法：{factor}，必须为正整数")
            }
            Self::InvalidSnapshotFormat(detail) => write!(f, "规范快照格式错误：{detail}"),
            Self::SnapshotChecksumMismatch {
                target_sum,
                actual_sum,
            } => write!(
                f,
                "规范快照校验和不匹配：预期 {target_sum:#018x}，实际 {actual_sum:#018x}"
            ),
            Self::ArithmeticOverflow(op) => write!(f, "时间轴换算发生溢出：{op}"),
        }
    }
}

impl Error for SnapSpecError {}

pub type SnapResult<T> = Result<T, SnapSpecError>;

fn ensure_finite_positive(value: f64, field: &'static str) -> SnapResult<f64> {
    if !value.is_finite() || value <= 0.0 {
        return Err(SnapSpecError::InvalidThreshold { field, value });
    }
    Ok(value)
}

fn ensure_finite_non_negative(value: f64, field: &'static str) -> SnapResult<f64> {
    if !value.is_finite() || value < 0.0 {
        return Err(SnapSpecError::InvalidThreshold { field, value });
    }
    Ok(value)
}

fn validate_id(id: &str) -> SnapResult<()> {
    if id.is_empty()
        || id.contains('|')
        || id.contains('\n')
        || id.contains('\r')
        || id.contains('=')
    {
        return Err(SnapSpecError::InvalidTargetId(id.to_owned()));
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    numerator: u8,
    denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> SnapResult<Self> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 64 || !valid_denom {
            return Err(SnapSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn numerator(self) -> u8 {
        self.numerator
    }

    pub fn denominator(self) -> u8 {
        self.denominator
    }

    pub fn ticks_per_beat(self, ppq: u32) -> SnapResult<i64> {
        if !(24..=MAX_PPQ).contains(&ppq) {
            return Err(SnapSpecError::InvalidPpq(ppq));
        }
        let whole_ticks = i64::from(ppq)
            .checked_mul(4)
            .ok_or(SnapSpecError::ArithmeticOverflow("计算全音符刻度"))?;
        let denom = i64::from(self.denominator);
        if whole_ticks % denom != 0 {
            return Err(SnapSpecError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(whole_ticks / denom)
    }

    pub fn ticks_per_bar(self, ppq: u32) -> SnapResult<i64> {
        let beat_ticks = self.ticks_per_beat(ppq)?;
        beat_ticks
            .checked_mul(i64::from(self.numerator))
            .ok_or(SnapSpecError::ArithmeticOverflow("计算小节刻度"))
    }
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatTick {
    pub bar: i64,
    pub beat: u8,
    pub tick: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeBase {
    ppq: u32,
    signature: TimeSignature,
}

impl TimeBase {
    pub fn new(ppq: u32, signature: TimeSignature) -> SnapResult<Self> {
        let _ = signature.ticks_per_bar(ppq)?;
        Ok(Self { ppq, signature })
    }

    pub fn standard_four_four() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            signature: TimeSignature::default(),
        }
    }

    pub fn ppq(self) -> u32 {
        self.ppq
    }

    pub fn signature(self) -> TimeSignature {
        self.signature
    }

    pub fn ticks_per_quarter(self) -> i64 {
        i64::from(self.ppq)
    }

    pub fn ticks_per_beat(self) -> SnapResult<i64> {
        self.signature.ticks_per_beat(self.ppq)
    }

    pub fn ticks_per_bar(self) -> SnapResult<i64> {
        self.signature.ticks_per_bar(self.ppq)
    }

    pub fn tick_to_bar_beat(self, tick: i64) -> SnapResult<BarBeatTick> {
        let bar_ticks = self.ticks_per_bar()?;
        let beat_ticks = self.ticks_per_beat()?;
        let bar_index = tick.div_euclid(bar_ticks);
        let in_bar = tick.rem_euclid(bar_ticks);
        let beat_index = in_bar.div_euclid(beat_ticks);
        let tick_rem = in_bar.rem_euclid(beat_ticks);
        let bar_num = bar_index
            .checked_add(1)
            .ok_or(SnapSpecError::ArithmeticOverflow("计算小节编号"))?;
        let beat_u8 = u8::try_from(beat_index.saturating_add(1))
            .map_err(|_| SnapSpecError::ArithmeticOverflow("计算拍号"))?;
        Ok(BarBeatTick {
            bar: bar_num,
            beat: beat_u8,
            tick: tick_rem,
        })
    }

    pub fn division_ticks(self, division: GridDivision) -> SnapResult<i64> {
        let quarter = self.ticks_per_quarter();
        let bar_ticks = self.ticks_per_bar()?;
        let raw = match division {
            GridDivision::MultiBar(n) => {
                if n == 0 {
                    return Err(SnapSpecError::InvalidGridFactor(n));
                }
                bar_ticks
                    .checked_mul(i64::from(n))
                    .ok_or(SnapSpecError::ArithmeticOverflow("计算多小节刻度"))?
            }
            GridDivision::Bar => bar_ticks,
            GridDivision::Half => quarter
                .checked_mul(2)
                .ok_or(SnapSpecError::ArithmeticOverflow("计算二分音符刻度"))?,
            GridDivision::Quarter => quarter,
            GridDivision::Eighth => (quarter / 2).max(1),
            GridDivision::Sixteenth => (quarter / 4).max(1),
            GridDivision::ThirtySecond => (quarter / 8).max(1),
            GridDivision::TripletHalf => ((quarter * 4) / 3).max(1),
            GridDivision::TripletQuarter => ((quarter * 2) / 3).max(1),
            GridDivision::TripletEighth => (quarter / 3).max(1),
            GridDivision::TripletSixteenth => (quarter / 6).max(1),
            GridDivision::DottedQuarter => ((quarter * 3) / 2).max(1),
            GridDivision::DottedEighth => ((quarter * 3) / 4).max(1),
            GridDivision::DottedSixteenth => ((quarter * 3) / 8).max(1),
        };
        Ok(raw.max(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportScale {
    scroll_tick: i64,
    pixels_per_quarter: f64,
}

impl ViewportScale {
    pub fn new(scroll_tick: i64, pixels_per_quarter: f64) -> SnapResult<Self> {
        if !pixels_per_quarter.is_finite() || pixels_per_quarter <= 0.0 {
            return Err(SnapSpecError::InvalidPixelScale(pixels_per_quarter));
        }
        Ok(Self {
            scroll_tick,
            pixels_per_quarter,
        })
    }

    pub fn scroll_tick(self) -> i64 {
        self.scroll_tick
    }

    pub fn pixels_per_quarter(self) -> f64 {
        self.pixels_per_quarter
    }

    pub fn pixels_per_tick(self, time_base: TimeBase) -> f64 {
        self.pixels_per_quarter / (time_base.ticks_per_quarter() as f64)
    }

    pub fn tick_to_px(self, time_base: TimeBase, tick: i64) -> SnapResult<f64> {
        let delta = tick
            .checked_sub(self.scroll_tick)
            .ok_or(SnapSpecError::ArithmeticOverflow("计算屏幕像素偏移"))?;
        let px = (delta as f64) * self.pixels_per_tick(time_base);
        if !px.is_finite() {
            return Err(SnapSpecError::ArithmeticOverflow("像素坐标非有限值"));
        }
        Ok(px)
    }

    pub fn px_to_tick(self, time_base: TimeBase, px: f64) -> SnapResult<i64> {
        if !px.is_finite() {
            return Err(SnapSpecError::InvalidPointerValue(px));
        }
        let ticks_f = px / self.pixels_per_tick(time_base);
        if !ticks_f.is_finite() {
            return Err(SnapSpecError::ArithmeticOverflow("刻度坐标非有限值"));
        }
        let offset = ticks_f.round() as i64;
        self.scroll_tick
            .checked_add(offset)
            .ok_or(SnapSpecError::ArithmeticOverflow("还原时间轴刻度"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridFamily {
    Straight,
    Triplet,
    Dotted,
}

impl GridFamily {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Straight => "平分网格",
            Self::Triplet => "三连音网格",
            Self::Dotted => "附点网格",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridDivision {
    MultiBar(u32),
    Bar,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    TripletHalf,
    TripletQuarter,
    TripletEighth,
    TripletSixteenth,
    DottedQuarter,
    DottedEighth,
    DottedSixteenth,
}

impl GridDivision {
    pub fn family(self) -> GridFamily {
        match self {
            Self::TripletHalf
            | Self::TripletQuarter
            | Self::TripletEighth
            | Self::TripletSixteenth => GridFamily::Triplet,
            Self::DottedQuarter | Self::DottedEighth | Self::DottedSixteenth => GridFamily::Dotted,
            _ => GridFamily::Straight,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MultiBar(_) => "多小节",
            Self::Bar => "小节",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::TripletHalf => "二分三连音",
            Self::TripletQuarter => "四分三连音",
            Self::TripletEighth => "八分三连音",
            Self::TripletSixteenth => "十六分三连音",
            Self::DottedQuarter => "附点四分音符",
            Self::DottedEighth => "附点八分音符",
            Self::DottedSixteenth => "附点十六分音符",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveGridPolicy {
    pub min_major_spacing_px: f64,
    pub min_minor_spacing_px: f64,
    pub triplet_min_spacing_px: f64,
    pub dotted_min_spacing_px: f64,
    pub preferred_family: GridFamily,
    pub include_triplet_overlay: bool,
    pub include_dotted_overlay: bool,
    pub forced_division: Option<GridDivision>,
}

impl Default for AdaptiveGridPolicy {
    fn default() -> Self {
        Self {
            min_major_spacing_px: 48.0,
            min_minor_spacing_px: 14.0,
            triplet_min_spacing_px: 16.0,
            dotted_min_spacing_px: 18.0,
            preferred_family: GridFamily::Straight,
            include_triplet_overlay: false,
            include_dotted_overlay: false,
            forced_division: None,
        }
    }
}

impl AdaptiveGridPolicy {
    pub fn validate(&self) -> SnapResult<()> {
        let _ = ensure_finite_positive(self.min_major_spacing_px, "主网格最小像素间距")?;
        let _ = ensure_finite_positive(self.min_minor_spacing_px, "次网格最小像素间距")?;
        let _ = ensure_finite_positive(self.triplet_min_spacing_px, "三连音网格最小像素间距")?;
        let _ = ensure_finite_positive(self.dotted_min_spacing_px, "附点网格最小像素间距")?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridLine {
    pub tick: i64,
    pub screen_px: f64,
    pub division: GridDivision,
    pub target_kind: MagneticTargetKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdaptiveGridPlan {
    pub major_division: GridDivision,
    pub active_division: GridDivision,
    pub major_spacing_px: f64,
    pub active_spacing_px: f64,
    pub overlay_triplet_division: Option<GridDivision>,
    pub overlay_dotted_division: Option<GridDivision>,
}

impl AdaptiveGridPlan {
    pub fn build_lines(
        &self,
        time_base: TimeBase,
        scale: ViewportScale,
        start_tick: i64,
        end_tick: i64,
    ) -> SnapResult<Vec<GridLine>> {
        if start_tick > end_tick {
            return Err(SnapSpecError::InvalidViewportRange {
                start_tick,
                end_tick,
            });
        }
        let bar_ticks = time_base.ticks_per_bar()?;
        let beat_ticks = time_base.ticks_per_beat()?;
        let mut by_tick: BTreeMap<i64, GridLine> = BTreeMap::new();

        let mut layers: Vec<(GridDivision, MagneticTargetKind)> = vec![(
            self.active_division,
            division_to_target_kind(self.active_division),
        )];
        if let Some(trip_div) = self.overlay_triplet_division {
            layers.push((trip_div, MagneticTargetKind::GridTriplet));
        }
        if let Some(dot_div) = self.overlay_dotted_division {
            layers.push((dot_div, MagneticTargetKind::GridDotted));
        }
        layers.push((
            self.major_division,
            division_to_target_kind(self.major_division),
        ));

        for (division, fallback_kind) in layers {
            let step = time_base.division_ticks(division)?;
            let first = align_tick_ceil(start_tick, step)?;
            let mut cursor = first;
            let mut guard = 0usize;
            while cursor <= end_tick {
                guard += 1;
                if guard > 20000 {
                    break;
                }
                let kind = if cursor.rem_euclid(bar_ticks) == 0 {
                    MagneticTargetKind::GridBar
                } else if cursor.rem_euclid(beat_ticks) == 0
                    && division.family() == GridFamily::Straight
                {
                    MagneticTargetKind::GridBeat
                } else {
                    fallback_kind
                };
                let screen_px = scale.tick_to_px(time_base, cursor)?;
                let candidate = GridLine {
                    tick: cursor,
                    screen_px,
                    division,
                    target_kind: kind,
                };
                match by_tick.get(&cursor) {
                    Some(existing)
                        if existing.target_kind.default_priority()
                            >= candidate.target_kind.default_priority() => {}
                    _ => {
                        by_tick.insert(cursor, candidate);
                    }
                }
                match cursor.checked_add(step) {
                    Some(next) if next > cursor => cursor = next,
                    _ => break,
                }
            }
        }

        Ok(by_tick.into_values().collect())
    }
}

fn align_tick_ceil(tick: i64, step: i64) -> SnapResult<i64> {
    if step <= 0 {
        return Err(SnapSpecError::ArithmeticOverflow("网格步长必须为正数"));
    }
    let rem = tick.rem_euclid(step);
    if rem == 0 {
        return Ok(tick);
    }
    tick.checked_add(step - rem)
        .ok_or(SnapSpecError::ArithmeticOverflow("对齐网格起点"))
}

fn division_to_target_kind(division: GridDivision) -> MagneticTargetKind {
    match division {
        GridDivision::MultiBar(_) | GridDivision::Bar => MagneticTargetKind::GridBar,
        GridDivision::Half | GridDivision::Quarter => MagneticTargetKind::GridBeat,
        GridDivision::TripletHalf
        | GridDivision::TripletQuarter
        | GridDivision::TripletEighth
        | GridDivision::TripletSixteenth => MagneticTargetKind::GridTriplet,
        GridDivision::DottedQuarter
        | GridDivision::DottedEighth
        | GridDivision::DottedSixteenth => MagneticTargetKind::GridDotted,
        GridDivision::Eighth | GridDivision::Sixteenth | GridDivision::ThirtySecond => {
            MagneticTargetKind::GridSubdivision
        }
    }
}

fn spacing_px(time_base: TimeBase, scale: ViewportScale, div: GridDivision) -> SnapResult<f64> {
    let ticks = time_base.division_ticks(div)?;
    Ok((ticks as f64) * scale.pixels_per_tick(time_base))
}

pub fn resolve_adaptive_grid(
    time_base: TimeBase,
    scale: ViewportScale,
    policy: &AdaptiveGridPolicy,
) -> SnapResult<AdaptiveGridPlan> {
    policy.validate()?;

    let major_candidates = [
        GridDivision::Quarter,
        GridDivision::Half,
        GridDivision::Bar,
        GridDivision::MultiBar(2),
        GridDivision::MultiBar(4),
        GridDivision::MultiBar(8),
        GridDivision::MultiBar(16),
    ];
    let mut major_division = GridDivision::MultiBar(16);
    let mut major_spacing_px = spacing_px(time_base, scale, major_division)?;
    for cand in major_candidates {
        let sp = spacing_px(time_base, scale, cand)?;
        if sp >= policy.min_major_spacing_px {
            major_division = cand;
            major_spacing_px = sp;
            break;
        }
    }

    let pick_finest =
        |cands: &[GridDivision], min_px: f64| -> SnapResult<Option<(GridDivision, f64)>> {
            for &div in cands {
                let sp = spacing_px(time_base, scale, div)?;
                if sp >= min_px {
                    return Ok(Some((div, sp)));
                }
            }
            Ok(None)
        };

    let straight_order = [
        GridDivision::ThirtySecond,
        GridDivision::Sixteenth,
        GridDivision::Eighth,
        GridDivision::Quarter,
        GridDivision::Half,
        GridDivision::Bar,
        GridDivision::MultiBar(2),
        GridDivision::MultiBar(4),
        GridDivision::MultiBar(8),
        GridDivision::MultiBar(16),
    ];
    let triplet_order = [
        GridDivision::TripletSixteenth,
        GridDivision::TripletEighth,
        GridDivision::TripletQuarter,
        GridDivision::TripletHalf,
    ];
    let dotted_order = [
        GridDivision::DottedSixteenth,
        GridDivision::DottedEighth,
        GridDivision::DottedQuarter,
    ];

    let (active_division, active_spacing_px) = if let Some(forced) = policy.forced_division {
        (forced, spacing_px(time_base, scale, forced)?)
    } else {
        match policy.preferred_family {
            GridFamily::Straight => {
                match pick_finest(&straight_order, policy.min_minor_spacing_px)? {
                    Some(pair) => pair,
                    None => (major_division, major_spacing_px),
                }
            }
            GridFamily::Triplet => {
                match pick_finest(&triplet_order, policy.triplet_min_spacing_px)? {
                    Some(pair) => pair,
                    None => (major_division, major_spacing_px),
                }
            }
            GridFamily::Dotted => match pick_finest(&dotted_order, policy.dotted_min_spacing_px)? {
                Some(pair) => pair,
                None => (major_division, major_spacing_px),
            },
        }
    };

    let overlay_triplet_division =
        if policy.include_triplet_overlay && active_division.family() != GridFamily::Triplet {
            pick_finest(&triplet_order, policy.triplet_min_spacing_px)?.map(|(d, _)| d)
        } else {
            None
        };

    let overlay_dotted_division =
        if policy.include_dotted_overlay && active_division.family() != GridFamily::Dotted {
            pick_finest(&dotted_order, policy.dotted_min_spacing_px)?.map(|(d, _)| d)
        } else {
            None
        };

    Ok(AdaptiveGridPlan {
        major_division,
        active_division,
        major_spacing_px,
        active_spacing_px,
        overlay_triplet_division,
        overlay_dotted_division,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapMode {
    Off,
    Absolute,
    Relative,
    RelativePreserveFine,
}

impl SnapMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭吸附",
            Self::Absolute => "绝对吸附",
            Self::Relative => "相对吸附",
            Self::RelativePreserveFine => "相对偏移优先保留",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Absolute => "absolute",
            Self::Relative => "relative",
            Self::RelativePreserveFine => "relative_preserve_fine",
        }
    }

    pub fn parse_code(code: &str) -> SnapResult<Self> {
        match code {
            "off" => Ok(Self::Off),
            "absolute" => Ok(Self::Absolute),
            "relative" => Ok(Self::Relative),
            "relative_preserve_fine" => Ok(Self::RelativePreserveFine),
            _ => Err(SnapSpecError::InvalidSnapshotFormat(format!(
                "未知的吸附模式：{code}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MagneticTargetKind {
    GridSubdivision,
    GridDotted,
    GridTriplet,
    GridBeat,
    GridBar,
    Transient,
    ClipEnd,
    ClipStart,
    LoopBoundary,
    Marker,
    Playhead,
}

impl MagneticTargetKind {
    pub fn default_priority(self) -> u16 {
        match self {
            Self::Playhead => 1000,
            Self::Marker => 950,
            Self::LoopBoundary => 900,
            Self::ClipStart => 820,
            Self::ClipEnd => 810,
            Self::Transient => 740,
            Self::GridBar => 680,
            Self::GridBeat => 600,
            Self::GridTriplet => 560,
            Self::GridDotted => 540,
            Self::GridSubdivision => 500,
        }
    }

    pub fn is_grid(self) -> bool {
        matches!(
            self,
            Self::GridBar
                | Self::GridBeat
                | Self::GridTriplet
                | Self::GridDotted
                | Self::GridSubdivision
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Playhead => "播放头",
            Self::Marker => "标记点",
            Self::LoopBoundary => "循环边界",
            Self::ClipStart => "片段起点",
            Self::ClipEnd => "片段终点",
            Self::Transient => "瞬态点",
            Self::GridBar => "小节网格",
            Self::GridBeat => "拍网格",
            Self::GridTriplet => "三连音网格",
            Self::GridDotted => "附点网格",
            Self::GridSubdivision => "细分网格",
        }
    }

    pub fn all_kinds() -> [MagneticTargetKind; 11] {
        [
            Self::Playhead,
            Self::Marker,
            Self::LoopBoundary,
            Self::ClipStart,
            Self::ClipEnd,
            Self::Transient,
            Self::GridBar,
            Self::GridBeat,
            Self::GridTriplet,
            Self::GridDotted,
            Self::GridSubdivision,
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MagneticTarget {
    pub id: String,
    pub kind: MagneticTargetKind,
    pub tick: i64,
    pub label: String,
    pub priority_boost: i16,
}

impl MagneticTarget {
    pub fn new(
        id: impl Into<String>,
        kind: MagneticTargetKind,
        tick: i64,
        label: impl Into<String>,
    ) -> SnapResult<Self> {
        let id_str = id.into();
        validate_id(&id_str)?;
        Ok(Self {
            id: id_str,
            kind,
            tick,
            label: label.into(),
            priority_boost: 0,
        })
    }

    pub fn with_priority_boost(mut self, boost: i16) -> Self {
        self.priority_boost = boost;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MagneticPriorityTable {
    priorities: BTreeMap<MagneticTargetKind, u16>,
    enabled: BTreeSet<MagneticTargetKind>,
    radius_multipliers: BTreeMap<MagneticTargetKind, f64>,
}

impl Default for MagneticPriorityTable {
    fn default() -> Self {
        let mut priorities = BTreeMap::new();
        let mut enabled = BTreeSet::new();
        let mut radius_multipliers = BTreeMap::new();
        for kind in MagneticTargetKind::all_kinds() {
            priorities.insert(kind, kind.default_priority());
            enabled.insert(kind);
            radius_multipliers.insert(kind, 1.0);
        }
        Self {
            priorities,
            enabled,
            radius_multipliers,
        }
    }
}

impl MagneticPriorityTable {
    pub fn set_enabled(&mut self, kind: MagneticTargetKind, active: bool) {
        if active {
            self.enabled.insert(kind);
        } else {
            self.enabled.remove(&kind);
        }
    }

    pub fn is_enabled(&self, kind: MagneticTargetKind) -> bool {
        self.enabled.contains(&kind)
    }

    pub fn set_priority(&mut self, kind: MagneticTargetKind, priority: u16) {
        self.priorities.insert(kind, priority);
    }

    pub fn priority_of(&self, kind: MagneticTargetKind) -> u16 {
        match self.priorities.get(&kind).copied() {
            Some(v) => v,
            None => kind.default_priority(),
        }
    }

    pub fn set_radius_multiplier(
        &mut self,
        kind: MagneticTargetKind,
        value: f64,
    ) -> SnapResult<()> {
        if !value.is_finite() || value <= 0.0 || value > 4.0 {
            return Err(SnapSpecError::InvalidRadiusMultiplier { kind, value });
        }
        self.radius_multipliers.insert(kind, value);
        Ok(())
    }

    pub fn radius_multiplier_of(&self, kind: MagneticTargetKind) -> f64 {
        match self.radius_multipliers.get(&kind).copied() {
            Some(v) => v,
            None => 1.0,
        }
    }

    pub fn effective_priority(&self, target: &MagneticTarget) -> i32 {
        i32::from(self.priority_of(target.kind)) + i32::from(target.priority_boost)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HysteresisConfig {
    pub enter_threshold_px: f64,
    pub release_threshold_px: f64,
    pub switch_margin_px: f64,
    pub escape_velocity_px_per_sec: f64,
    pub magnet_strength_pct: f64,
}

impl Default for HysteresisConfig {
    fn default() -> Self {
        Self {
            enter_threshold_px: 8.0,
            release_threshold_px: 16.0,
            switch_margin_px: 2.0,
            escape_velocity_px_per_sec: 1400.0,
            magnet_strength_pct: 100.0,
        }
    }
}

impl HysteresisConfig {
    pub fn validate(&self) -> SnapResult<()> {
        let enter_px = ensure_finite_non_negative(self.enter_threshold_px, "进入迟滞阈值")?;
        let release_px = ensure_finite_non_negative(self.release_threshold_px, "脱离迟滞阈值")?;
        let _ = ensure_finite_non_negative(self.switch_margin_px, "切换防抖边距")?;
        if release_px < enter_px {
            return Err(SnapSpecError::InvalidHysteresisOrder {
                enter_px,
                release_px,
            });
        }
        if !self.escape_velocity_px_per_sec.is_finite() || self.escape_velocity_px_per_sec <= 0.0 {
            return Err(SnapSpecError::InvalidEscapeVelocity(
                self.escape_velocity_px_per_sec,
            ));
        }
        if !self.magnet_strength_pct.is_finite()
            || self.magnet_strength_pct < 0.0
            || self.magnet_strength_pct > 100.0
        {
            return Err(SnapSpecError::InvalidStrengthPct(self.magnet_strength_pct));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EngagedTargetState {
    pub target_id: String,
    pub kind: MagneticTargetKind,
    pub target_tick: i64,
    pub last_distance_px: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HysteresisAction {
    Bypassed,
    Unengaged,
    Entered,
    HeldByHysteresis,
    SwitchedByPriority,
    SwitchedByProximity,
    ReleasedPastThreshold,
    ReleasedByVelocity,
}

impl HysteresisAction {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Bypassed => "已绕过吸附",
            Self::Unengaged => "未进入吸附范围",
            Self::Entered => "进入磁性吸附",
            Self::HeldByHysteresis => "迟滞区间保持锁定",
            Self::SwitchedByPriority => "按更高优先级切换目标",
            Self::SwitchedByProximity => "按更近距离切换目标",
            Self::ReleasedPastThreshold => "超出脱离阈值释放锁定",
            Self::ReleasedByVelocity => "高速拖动逃逸释放锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArbitrationCandidate {
    pub target_id: String,
    pub kind: MagneticTargetKind,
    pub tick: i64,
    pub effective_priority: i32,
    pub distance_px: f64,
    pub within_enter: bool,
    pub within_release: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapDecision {
    pub raw_tick: i64,
    pub snapped_tick: i64,
    pub action: HysteresisAction,
    pub selected_target: Option<ArbitrationCandidate>,
    pub competing_candidates: Vec<ArbitrationCandidate>,
    pub relative_offset_preserved: i64,
}

#[derive(Debug, Clone)]
pub struct HysteresisTracker {
    engaged: Option<EngagedTargetState>,
    enter_count: u64,
    hold_count: u64,
    switch_count: u64,
    release_count: u64,
}

impl Default for HysteresisTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl HysteresisTracker {
    pub fn new() -> Self {
        Self {
            engaged: None,
            enter_count: 0,
            hold_count: 0,
            switch_count: 0,
            release_count: 0,
        }
    }

    pub fn reset(&mut self) {
        self.engaged = None;
    }

    pub fn engaged(&self) -> Option<&EngagedTargetState> {
        self.engaged.as_ref()
    }

    pub fn enter_count(&self) -> u64 {
        self.enter_count
    }

    pub fn hold_count(&self) -> u64 {
        self.hold_count
    }

    pub fn switch_count(&self) -> u64 {
        self.switch_count
    }

    pub fn release_count(&self) -> u64 {
        self.release_count
    }
}

#[derive(Debug, Clone)]
pub struct SnapRequest {
    pub pointer_tick: i64,
    pub drag_origin_tick: i64,
    pub relative_offset_tick: i64,
    pub pointer_velocity_px_per_sec: f64,
    pub fine_bypass: bool,
    pub mode: SnapMode,
}

impl SnapRequest {
    pub fn absolute(pointer_tick: i64) -> Self {
        Self {
            pointer_tick,
            drag_origin_tick: pointer_tick,
            relative_offset_tick: 0,
            pointer_velocity_px_per_sec: 0.0,
            fine_bypass: false,
            mode: SnapMode::Absolute,
        }
    }

    pub fn relative(pointer_tick: i64, drag_origin_tick: i64, relative_offset_tick: i64) -> Self {
        Self {
            pointer_tick,
            drag_origin_tick,
            relative_offset_tick,
            pointer_velocity_px_per_sec: 0.0,
            fine_bypass: false,
            mode: SnapMode::Relative,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MagneticSnapEngine {
    time_base: TimeBase,
    grid_policy: AdaptiveGridPolicy,
    hysteresis: HysteresisConfig,
    priorities: MagneticPriorityTable,
    targets: BTreeMap<String, MagneticTarget>,
    tracker: HysteresisTracker,
}

impl MagneticSnapEngine {
    pub fn new(
        time_base: TimeBase,
        grid_policy: AdaptiveGridPolicy,
        hysteresis: HysteresisConfig,
        priorities: MagneticPriorityTable,
    ) -> SnapResult<Self> {
        grid_policy.validate()?;
        hysteresis.validate()?;
        Ok(Self {
            time_base,
            grid_policy,
            hysteresis,
            priorities,
            targets: BTreeMap::new(),
            tracker: HysteresisTracker::new(),
        })
    }

    pub fn time_base(&self) -> TimeBase {
        self.time_base
    }

    pub fn grid_policy(&self) -> &AdaptiveGridPolicy {
        &self.grid_policy
    }

    pub fn set_grid_policy(&mut self, policy: AdaptiveGridPolicy) -> SnapResult<()> {
        policy.validate()?;
        self.grid_policy = policy;
        Ok(())
    }

    pub fn hysteresis(&self) -> &HysteresisConfig {
        &self.hysteresis
    }

    pub fn set_hysteresis(&mut self, config: HysteresisConfig) -> SnapResult<()> {
        config.validate()?;
        self.hysteresis = config;
        Ok(())
    }

    pub fn priorities(&self) -> &MagneticPriorityTable {
        &self.priorities
    }

    pub fn priorities_mut(&mut self) -> &mut MagneticPriorityTable {
        &mut self.priorities
    }

    pub fn tracker(&self) -> &HysteresisTracker {
        &self.tracker
    }

    pub fn reset_hysteresis(&mut self) {
        self.tracker.reset();
    }

    pub fn insert_target(&mut self, target: MagneticTarget) -> SnapResult<()> {
        if self.targets.contains_key(&target.id) {
            return Err(SnapSpecError::DuplicateTargetId(target.id));
        }
        self.targets.insert(target.id.clone(), target);
        Ok(())
    }

    pub fn remove_target(&mut self, id: &str) -> bool {
        if self
            .tracker
            .engaged
            .as_ref()
            .is_some_and(|e| e.target_id == id)
        {
            self.tracker.engaged = None;
        }
        self.targets.remove(id).is_some()
    }

    pub fn target_count(&self) -> usize {
        self.targets.len()
    }

    pub fn resolve_grid(&self, scale: ViewportScale) -> SnapResult<AdaptiveGridPlan> {
        resolve_adaptive_grid(self.time_base, scale, &self.grid_policy)
    }

    pub fn evaluate_snap(
        &mut self,
        scale: ViewportScale,
        req: &SnapRequest,
    ) -> SnapResult<SnapDecision> {
        if !req.pointer_velocity_px_per_sec.is_finite() || req.pointer_velocity_px_per_sec < 0.0 {
            return Err(SnapSpecError::InvalidPointerValue(
                req.pointer_velocity_px_per_sec,
            ));
        }

        if req.mode == SnapMode::Off || req.fine_bypass {
            if self.tracker.engaged.is_some() {
                self.tracker.engaged = None;
                self.tracker.release_count += 1;
            }
            return Ok(SnapDecision {
                raw_tick: req.pointer_tick,
                snapped_tick: req.pointer_tick,
                action: HysteresisAction::Bypassed,
                selected_target: None,
                competing_candidates: Vec::new(),
                relative_offset_preserved: 0,
            });
        }

        if req.pointer_velocity_px_per_sec >= self.hysteresis.escape_velocity_px_per_sec {
            let had_lock = self.tracker.engaged.take().is_some();
            if had_lock {
                self.tracker.release_count += 1;
                return Ok(SnapDecision {
                    raw_tick: req.pointer_tick,
                    snapped_tick: req.pointer_tick,
                    action: HysteresisAction::ReleasedByVelocity,
                    selected_target: None,
                    competing_candidates: Vec::new(),
                    relative_offset_preserved: 0,
                });
            }
            return Ok(SnapDecision {
                raw_tick: req.pointer_tick,
                snapped_tick: req.pointer_tick,
                action: HysteresisAction::Bypassed,
                selected_target: None,
                competing_candidates: Vec::new(),
                relative_offset_preserved: 0,
            });
        }

        let query_tick = match req.mode {
            SnapMode::Relative | SnapMode::RelativePreserveFine => req
                .pointer_tick
                .checked_sub(req.relative_offset_tick)
                .ok_or(SnapSpecError::ArithmeticOverflow("计算相对偏移基准刻度"))?,
            SnapMode::Absolute | SnapMode::Off => req.pointer_tick,
        };

        let query_px = scale.tick_to_px(self.time_base, query_tick)?;
        let search_radius_px = (self.hysteresis.release_threshold_px * 4.0).max(32.0);
        let search_radius_ticks =
            (search_radius_px / scale.pixels_per_tick(self.time_base)).ceil() as i64;
        let window_start = query_tick.saturating_sub(search_radius_ticks);
        let window_end = query_tick.saturating_add(search_radius_ticks);

        let plan = self.resolve_grid(scale)?;
        let grid_lines = plan.build_lines(self.time_base, scale, window_start, window_end)?;

        let mut candidates: Vec<ArbitrationCandidate> = Vec::new();
        for target in self.targets.values() {
            if target.tick < window_start || target.tick > window_end {
                continue;
            }
            if !self.priorities.is_enabled(target.kind) {
                continue;
            }
            let mult = self.priorities.radius_multiplier_of(target.kind);
            let enter_lim = self.hysteresis.enter_threshold_px * mult;
            let release_lim = self.hysteresis.release_threshold_px * mult;
            let t_px = scale.tick_to_px(self.time_base, target.tick)?;
            let dist_px = (query_px - t_px).abs();
            if dist_px <= release_lim {
                candidates.push(ArbitrationCandidate {
                    target_id: target.id.clone(),
                    kind: target.kind,
                    tick: target.tick,
                    effective_priority: self.priorities.effective_priority(target),
                    distance_px: dist_px,
                    within_enter: dist_px <= enter_lim,
                    within_release: true,
                });
            }
        }

        for line in grid_lines {
            if !self.priorities.is_enabled(line.target_kind) {
                continue;
            }
            let mult = self.priorities.radius_multiplier_of(line.target_kind);
            let enter_lim = self.hysteresis.enter_threshold_px * mult;
            let release_lim = self.hysteresis.release_threshold_px * mult;
            let dist_px = (query_px - line.screen_px).abs();
            if dist_px <= release_lim {
                let id = format!("grid:{}:{}", line.target_kind.label_zh(), line.tick);
                candidates.push(ArbitrationCandidate {
                    target_id: id,
                    kind: line.target_kind,
                    tick: line.tick,
                    effective_priority: i32::from(self.priorities.priority_of(line.target_kind)),
                    distance_px: dist_px,
                    within_enter: dist_px <= enter_lim,
                    within_release: true,
                });
            }
        }

        candidates.sort_by(compare_candidates);

        let best_enter = candidates.iter().find(|c| c.within_enter).cloned();
        let current_engaged_opt = self.tracker.engaged.clone();

        let (action, chosen) = if let Some(prev) = current_engaged_opt {
            let prev_cand = candidates
                .iter()
                .find(|c| c.target_id == prev.target_id)
                .cloned();
            match prev_cand {
                Some(held) => {
                    if let Some(challenger) = best_enter {
                        if challenger.target_id == held.target_id {
                            self.tracker.hold_count += 1;
                            (HysteresisAction::HeldByHysteresis, Some(held))
                        } else if challenger.effective_priority > held.effective_priority {
                            self.tracker.switch_count += 1;
                            (HysteresisAction::SwitchedByPriority, Some(challenger))
                        } else if challenger.effective_priority == held.effective_priority
                            && challenger.distance_px + self.hysteresis.switch_margin_px
                                < held.distance_px
                        {
                            self.tracker.switch_count += 1;
                            (HysteresisAction::SwitchedByProximity, Some(challenger))
                        } else {
                            self.tracker.hold_count += 1;
                            (HysteresisAction::HeldByHysteresis, Some(held))
                        }
                    } else {
                        self.tracker.hold_count += 1;
                        (HysteresisAction::HeldByHysteresis, Some(held))
                    }
                }
                None => {
                    self.tracker.release_count += 1;
                    if let Some(next) = best_enter {
                        self.tracker.enter_count += 1;
                        (HysteresisAction::Entered, Some(next))
                    } else {
                        (HysteresisAction::ReleasedPastThreshold, None)
                    }
                }
            }
        } else if let Some(next) = best_enter {
            self.tracker.enter_count += 1;
            (HysteresisAction::Entered, Some(next))
        } else {
            (HysteresisAction::Unengaged, None)
        };

        self.tracker.engaged = chosen.as_ref().map(|c| EngagedTargetState {
            target_id: c.target_id.clone(),
            kind: c.kind,
            target_tick: c.tick,
            last_distance_px: c.distance_px,
        });

        let (snapped_tick, relative_offset_preserved) = if let Some(ref sel) = chosen {
            let apply_offset = match req.mode {
                SnapMode::Relative => req.relative_offset_tick,
                SnapMode::RelativePreserveFine => {
                    if sel.kind.is_grid() {
                        req.relative_offset_tick
                    } else {
                        0
                    }
                }
                SnapMode::Absolute | SnapMode::Off => 0,
            };
            let target_with_offset = sel
                .tick
                .checked_add(apply_offset)
                .ok_or(SnapSpecError::ArithmeticOverflow("应用相对偏移"))?;
            let blend = self.hysteresis.magnet_strength_pct / 100.0;
            let blended = if blend >= 1.0 {
                target_with_offset
            } else {
                let raw_f = req.pointer_tick as f64;
                let dst_f = target_with_offset as f64;
                (raw_f + (dst_f - raw_f) * blend).round() as i64
            };
            (blended, apply_offset)
        } else {
            (req.pointer_tick, 0)
        };

        Ok(SnapDecision {
            raw_tick: req.pointer_tick,
            snapped_tick,
            action,
            selected_target: chosen,
            competing_candidates: candidates,
            relative_offset_preserved,
        })
    }

    pub fn checksum_fnv1a64(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        for b in SNAPSHOT_HEADER.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(FNV_PRIME);
        }
        let body = self.format_payload();
        for b in body.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(FNV_PRIME);
        }
        h
    }

    fn format_payload(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "ppq={}|num={}|den={}|enter={:.4}|release={:.4}|margin={:.4}|strength={:.4}|maj={:.4}|min={:.4}|trip={:.4}|dot={:.4}|targets={}\n",
            self.time_base.ppq(),
            self.time_base.signature().numerator(),
            self.time_base.signature().denominator(),
            self.hysteresis.enter_threshold_px,
            self.hysteresis.release_threshold_px,
            self.hysteresis.switch_margin_px,
            self.hysteresis.magnet_strength_pct,
            self.grid_policy.min_major_spacing_px,
            self.grid_policy.min_minor_spacing_px,
            self.grid_policy.triplet_min_spacing_px,
            self.grid_policy.dotted_min_spacing_px,
            self.targets.len()
        ));
        for target in self.targets.values() {
            out.push_str(&format!(
                "target={}|kind={}|tick={}|boost={}\n",
                target.id,
                target.kind.default_priority(),
                target.tick,
                target.priority_boost
            ));
        }
        out
    }

    pub fn export_snapshot(&self) -> String {
        let payload = self.format_payload();
        let sum = self.checksum_fnv1a64();
        format!("{SNAPSHOT_HEADER}|checksum={sum:#018x}\n{payload}")
    }

    pub fn verify_snapshot(&self, snapshot: &str) -> SnapResult<u64> {
        let mut lines = snapshot.lines();
        let first = lines
            .next()
            .ok_or_else(|| SnapSpecError::InvalidSnapshotFormat("快照内容为空".to_owned()))?;
        let prefix = format!("{SNAPSHOT_HEADER}|checksum=0x");
        let hex = first.strip_prefix(&prefix).ok_or_else(|| {
            SnapSpecError::InvalidSnapshotFormat("快照头部标识或校验字段缺失".to_owned())
        })?;
        let target_sum = u64::from_str_radix(hex, 16).map_err(|_| {
            SnapSpecError::InvalidSnapshotFormat(format!("校验和十六进制非法：{hex}"))
        })?;
        let mut h = FNV_OFFSET_BASIS;
        for b in SNAPSHOT_HEADER.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(FNV_PRIME);
        }
        let rest_start = first.len() + 1;
        let payload = match snapshot.get(rest_start..) {
            Some(s) => s,
            None => "",
        };
        for b in payload.as_bytes() {
            h ^= u64::from(*b);
            h = h.wrapping_mul(FNV_PRIME);
        }
        if h != target_sum {
            return Err(SnapSpecError::SnapshotChecksumMismatch {
                target_sum,
                actual_sum: h,
            });
        }
        Ok(target_sum)
    }
}

fn compare_candidates(a: &ArbitrationCandidate, b: &ArbitrationCandidate) -> core::cmp::Ordering {
    b.effective_priority
        .cmp(&a.effective_priority)
        .then_with(|| a.distance_px.total_cmp(&b.distance_px))
        .then_with(|| b.kind.cmp(&a.kind))
        .then_with(|| a.tick.cmp(&b.tick))
        .then_with(|| a.target_id.cmp(&b.target_id))
}

#[cfg(test)]
mod tests;
