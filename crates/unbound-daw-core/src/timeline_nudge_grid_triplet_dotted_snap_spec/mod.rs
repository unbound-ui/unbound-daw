use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SWING_PERMILLE: u16 = 500;
const MAX_SWING_PERMILLE: u16 = 750;
const MAX_STRENGTH_PERMILLE: u16 = 1000;
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;
const MIN_REASONABLE_PPQ: u64 = 1;
const MAX_REASONABLE_PPQ: u64 = 96000;
const MAX_TIME_SIG_NUMERATOR: u16 = 64;
const MAX_TIME_SIG_DENOMINATOR: u16 = 64;
const MAX_GRID_POINTS_PER_WINDOW: usize = 65536;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NudgeGridSnapError {
    InvalidPpq(u64),
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidRatio {
        numerator: u64,
        denominator: u64,
    },
    InvalidSwingPermille(u16),
    InvalidStrengthPermille(u16),
    InvalidMagneticRadius {
        capture: u64,
        release: u64,
    },
    InvalidWindowRange {
        start_tick: u64,
        end_tick: u64,
    },
    WindowTooDense {
        max_points: usize,
    },
    InvalidStepCount(u64),
    InvalidSampleRate(u32),
    InvalidZoomScale,
    InvalidTrackBounds {
        start_tick: u64,
        end_tick: u64,
    },
    TickUnderflow,
    TickOverflow,
    EmptyMeterMap,
    NonMonotonicMeterMap,
    EmptyCandidates,
    DuplicateClipId(u64),
    ClipLocked(u64),
    TrackOverlapDetected {
        track_id: u64,
        first_clip_id: u64,
        second_clip_id: u64,
    },
    InvalidBarPosition(u64),
}

impl NudgeGridSnapError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPpq(ppq) => format!(
                "每四分音符刻度数（PPQ）无效：{}，有效范围为 {} 至 {}",
                ppq, MIN_REASONABLE_PPQ, MAX_REASONABLE_PPQ
            ),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => format!(
                "拍号无效：{}/{}，分子须为 1 至 {}，分母须为 1 至 {} 的二的幂",
                numerator, denominator, MAX_TIME_SIG_NUMERATOR, MAX_TIME_SIG_DENOMINATOR
            ),
            Self::InvalidRatio {
                numerator,
                denominator,
            } => {
                format!(
                    "节奏比例无效：{}/{}，分子与分母均必须大于零",
                    numerator, denominator
                )
            }
            Self::InvalidSwingPermille(v) => format!(
                "摇摆百分比无效：{}‰，有效范围为 {}‰ 至 {}‰",
                v, MIN_SWING_PERMILLE, MAX_SWING_PERMILLE
            ),
            Self::InvalidStrengthPermille(v) => {
                format!(
                    "磁吸强度无效：{}‰，有效范围为 0‰ 至 {}‰",
                    v, MAX_STRENGTH_PERMILLE
                )
            }
            Self::InvalidMagneticRadius { capture, release } => format!(
                "磁吸半径无效：捕获半径 {} 不得大于释放滞后半径 {}",
                capture, release
            ),
            Self::InvalidWindowRange {
                start_tick,
                end_tick,
            } => {
                format!(
                    "网格时间窗口无效：起点 {} 大于终点 {}",
                    start_tick, end_tick
                )
            }
            Self::WindowTooDense { max_points } => {
                format!("时间窗口网格点数量超出上限 {}", max_points)
            }
            Self::InvalidStepCount(count) => format!("微调步数无效：{}，必须大于零", count),
            Self::InvalidSampleRate(rate) => format!("采样率无效：{} 赫兹，必须大于零", rate),
            Self::InvalidZoomScale => {
                "缩放比例无效，每像素刻度数必须大于零且为有限数值".to_string()
            }
            Self::InvalidTrackBounds {
                start_tick,
                end_tick,
            } => {
                format!("轨道边界无效：起点 {} 大于终点 {}", start_tick, end_tick)
            }
            Self::TickUnderflow => "时间刻度计算发生负向下溢".to_string(),
            Self::TickOverflow => "时间刻度计算发生正向上溢".to_string(),
            Self::EmptyMeterMap => "拍号映射表不能为空".to_string(),
            Self::NonMonotonicMeterMap => "拍号映射表的起始小节与起始刻度必须严格递增".to_string(),
            Self::EmptyCandidates => "吸附候选目标列表为空".to_string(),
            Self::DuplicateClipId(id) => format!("批量微调中存在重复的片段编号：{}", id),
            Self::ClipLocked(id) => format!("片段 {} 已锁定，禁止执行微调", id),
            Self::TrackOverlapDetected {
                track_id,
                first_clip_id,
                second_clip_id,
            } => format!(
                "轨道 {} 微调后片段 {} 与片段 {} 发生重叠",
                track_id, first_clip_id, second_clip_id
            ),
            Self::InvalidBarPosition(bar) => format!("小节编号无效：{}，必须从 1 开始", bar),
        }
    }
}

impl fmt::Display for NudgeGridSnapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for NudgeGridSnapError {}

fn validate_ppq(ppq: u64) -> Result<(), NudgeGridSnapError> {
    if !(MIN_REASONABLE_PPQ..=MAX_REASONABLE_PPQ).contains(&ppq) {
        return Err(NudgeGridSnapError::InvalidPpq(ppq));
    }
    Ok(())
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

fn mul_div_round_nearest(value: u128, num: u128, den: u128) -> Result<u64, NudgeGridSnapError> {
    if den == 0 {
        return Err(NudgeGridSnapError::InvalidRatio {
            numerator: 0,
            denominator: 0,
        });
    }
    let prod = value
        .checked_mul(num)
        .ok_or(NudgeGridSnapError::TickOverflow)?;
    let half = den / 2;
    let rounded = prod
        .checked_add(half)
        .ok_or(NudgeGridSnapError::TickOverflow)?
        / den;
    u64::try_from(rounded).map_err(|_| NudgeGridSnapError::TickOverflow)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RationalTick {
    pub whole: i128,
    pub rem: u64,
    pub den: u64,
}

impl RationalTick {
    pub fn from_ratio(num: i128, den: u64) -> Result<Self, NudgeGridSnapError> {
        if den == 0 {
            return Err(NudgeGridSnapError::InvalidRatio {
                numerator: 0,
                denominator: 0,
            });
        }
        let d = i128::from(den);
        let mut whole = num.div_euclid(d);
        let mut rem = num.rem_euclid(d) as u128;
        let mut den_u = u128::from(den);
        if rem == 0 {
            den_u = 1;
        } else {
            let g = gcd_u128(rem, den_u);
            rem /= g;
            den_u /= g;
        }
        if rem == den_u {
            whole = whole
                .checked_add(1)
                .ok_or(NudgeGridSnapError::TickOverflow)?;
            rem = 0;
            den_u = 1;
        }
        let rem_u64 = u64::try_from(rem).map_err(|_| NudgeGridSnapError::TickOverflow)?;
        let den_u64 = u64::try_from(den_u).map_err(|_| NudgeGridSnapError::TickOverflow)?;
        Ok(Self {
            whole,
            rem: rem_u64,
            den: den_u64,
        })
    }

    pub fn from_integer(whole: i128) -> Self {
        Self {
            whole,
            rem: 0,
            den: 1,
        }
    }

    pub fn add(self, rhs: Self) -> Result<Self, NudgeGridSnapError> {
        let g = gcd_u128(u128::from(self.den), u128::from(rhs.den));
        let common_den = (u128::from(self.den) / g)
            .checked_mul(u128::from(rhs.den))
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let lhs_rem = u128::from(self.rem)
            .checked_mul(common_den / u128::from(self.den))
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let rhs_rem = u128::from(rhs.rem)
            .checked_mul(common_den / u128::from(rhs.den))
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let sum_rem = lhs_rem
            .checked_add(rhs_rem)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let carry = (sum_rem / common_den) as i128;
        let rem_part = sum_rem % common_den;
        let whole = self
            .whole
            .checked_add(rhs.whole)
            .and_then(|w| w.checked_add(carry))
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let mut rem_out = rem_part;
        let mut den_out = common_den;
        if rem_out == 0 {
            den_out = 1;
        } else {
            let rg = gcd_u128(rem_out, den_out);
            rem_out /= rg;
            den_out /= rg;
        }
        Ok(Self {
            whole,
            rem: u64::try_from(rem_out).map_err(|_| NudgeGridSnapError::TickOverflow)?,
            den: u64::try_from(den_out).map_err(|_| NudgeGridSnapError::TickOverflow)?,
        })
    }

    pub fn mul_u64(self, factor: u64) -> Result<Self, NudgeGridSnapError> {
        let f = i128::from(factor);
        let w = self
            .whole
            .checked_mul(f)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let rem_num = i128::from(self.rem)
            .checked_mul(f)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let rem_rat = Self::from_ratio(rem_num, self.den)?;
        Self::from_integer(w).add(rem_rat)
    }

    pub fn is_exact_integer(self) -> bool {
        self.rem == 0
    }

    pub fn floor_tick_u64(self) -> Result<u64, NudgeGridSnapError> {
        if self.whole < 0 {
            return Err(NudgeGridSnapError::TickUnderflow);
        }
        u64::try_from(self.whole).map_err(|_| NudgeGridSnapError::TickOverflow)
    }

    pub fn ceil_tick_u64(self) -> Result<u64, NudgeGridSnapError> {
        let base = if self.rem > 0 {
            self.whole
                .checked_add(1)
                .ok_or(NudgeGridSnapError::TickOverflow)?
        } else {
            self.whole
        };
        if base < 0 {
            return Err(NudgeGridSnapError::TickUnderflow);
        }
        u64::try_from(base).map_err(|_| NudgeGridSnapError::TickOverflow)
    }

    pub fn nearest_tick_u64(self) -> Result<u64, NudgeGridSnapError> {
        let twice_rem = u128::from(self.rem)
            .checked_mul(2)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let base = if twice_rem >= u128::from(self.den) {
            self.whole
                .checked_add(1)
                .ok_or(NudgeGridSnapError::TickOverflow)?
        } else {
            self.whole
        };
        if base < 0 {
            return Err(NudgeGridSnapError::TickUnderflow);
        }
        u64::try_from(base).map_err(|_| NudgeGridSnapError::TickOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteValue {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    OneTwentyEighth,
}

impl NoteValue {
    pub fn denominator(self) -> u64 {
        match self {
            Self::Whole => 1,
            Self::Half => 2,
            Self::Quarter => 4,
            Self::Eighth => 8,
            Self::Sixteenth => 16,
            Self::ThirtySecond => 32,
            Self::SixtyFourth => 64,
            Self::OneTwentyEighth => 128,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::SixtyFourth => "六十四分音符",
            Self::OneTwentyEighth => "一百二十八分音符",
        }
    }

    pub fn base_ticks_rational(self, ppq: u64) -> Result<RationalTick, NudgeGridSnapError> {
        validate_ppq(ppq)?;
        let num = i128::from(ppq)
            .checked_mul(4)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        RationalTick::from_ratio(num, self.denominator())
    }

    pub fn base_ticks(self, ppq: u64) -> Result<u64, NudgeGridSnapError> {
        self.base_ticks_rational(ppq)?.nearest_tick_u64()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RhythmModifier {
    Straight,
    Triplet,
    Dotted,
    DoubleDotted,
    Quintuplet,
    Sextuplet,
    Septuplet,
    CustomRatio { numerator: u64, denominator: u64 },
}

impl RhythmModifier {
    pub fn ratio(self) -> Result<(u64, u64), NudgeGridSnapError> {
        match self {
            Self::Straight => Ok((1, 1)),
            Self::Triplet => Ok((2, 3)),
            Self::Dotted => Ok((3, 2)),
            Self::DoubleDotted => Ok((7, 4)),
            Self::Quintuplet => Ok((4, 5)),
            Self::Sextuplet => Ok((2, 3)),
            Self::Septuplet => Ok((4, 7)),
            Self::CustomRatio {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(NudgeGridSnapError::InvalidRatio {
                        numerator,
                        denominator,
                    });
                }
                let g = gcd_u128(u128::from(numerator), u128::from(denominator));
                Ok((
                    (u128::from(numerator) / g) as u64,
                    (u128::from(denominator) / g) as u64,
                ))
            }
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Straight => "常规",
            Self::Triplet => "三连音",
            Self::Dotted => "附点",
            Self::DoubleDotted => "双附点",
            Self::Quintuplet => "五连音",
            Self::Sextuplet => "六连音",
            Self::Septuplet => "七连音",
            Self::CustomRatio { .. } => "自定义比例",
        }
    }

    pub fn is_triplet_like(self) -> bool {
        matches!(self, Self::Triplet | Self::Sextuplet)
    }

    pub fn is_dotted_like(self) -> bool {
        matches!(self, Self::Dotted | Self::DoubleDotted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct GridDivision {
    pub value: NoteValue,
    pub modifier: RhythmModifier,
}

impl GridDivision {
    pub fn new(value: NoteValue, modifier: RhythmModifier) -> Self {
        Self { value, modifier }
    }

    pub fn straight(value: NoteValue) -> Self {
        Self {
            value,
            modifier: RhythmModifier::Straight,
        }
    }

    pub fn triplet(value: NoteValue) -> Self {
        Self {
            value,
            modifier: RhythmModifier::Triplet,
        }
    }

    pub fn dotted(value: NoteValue) -> Self {
        Self {
            value,
            modifier: RhythmModifier::Dotted,
        }
    }

    pub fn step_ticks_rational(self, ppq: u64) -> Result<RationalTick, NudgeGridSnapError> {
        validate_ppq(ppq)?;
        let (mod_num, mod_den) = self.modifier.ratio()?;
        let num = i128::from(ppq)
            .checked_mul(4)
            .and_then(|v| v.checked_mul(i128::from(mod_num)))
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let den = self
            .value
            .denominator()
            .checked_mul(mod_den)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        RationalTick::from_ratio(num, den)
    }

    pub fn step_ticks(self, ppq: u64) -> Result<u64, NudgeGridSnapError> {
        self.step_ticks_rational(ppq)?.nearest_tick_u64()
    }

    pub fn is_exact_for_ppq(self, ppq: u64) -> Result<bool, NudgeGridSnapError> {
        Ok(self.step_ticks_rational(ppq)?.is_exact_integer())
    }

    pub fn label_zh(self) -> String {
        match self.modifier {
            RhythmModifier::Straight => self.value.label_zh().to_string(),
            RhythmModifier::CustomRatio {
                numerator,
                denominator,
            } => {
                format!("{}（{}:{}）", self.value.label_zh(), numerator, denominator)
            }
            other => format!("{}{}", other.label_zh(), self.value.label_zh()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, NudgeGridSnapError> {
        if numerator == 0
            || numerator > MAX_TIME_SIG_NUMERATOR
            || denominator == 0
            || denominator > MAX_TIME_SIG_DENOMINATOR
            || !denominator.is_power_of_two()
        {
            return Err(NudgeGridSnapError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn three_four() -> Self {
        Self {
            numerator: 3,
            denominator: 4,
        }
    }

    pub fn six_eight() -> Self {
        Self {
            numerator: 6,
            denominator: 8,
        }
    }

    pub fn beat_ticks(self, ppq: u64) -> Result<u64, NudgeGridSnapError> {
        validate_ppq(ppq)?;
        mul_div_round_nearest(u128::from(ppq), 4, u128::from(self.denominator))
    }

    pub fn bar_ticks(self, ppq: u64) -> Result<u64, NudgeGridSnapError> {
        let beat = self.beat_ticks(ppq)?;
        beat.checked_mul(u64::from(self.numerator))
            .ok_or(NudgeGridSnapError::TickOverflow)
    }

    pub fn is_compound(self) -> bool {
        self.numerator >= 6 && self.numerator % 3 == 0 && self.denominator >= 8
    }

    pub fn compound_dotted_beat_ticks(self, ppq: u64) -> Result<Option<u64>, NudgeGridSnapError> {
        if !self.is_compound() {
            return Ok(None);
        }
        let sub = self.beat_ticks(ppq)?;
        let dotted = sub.checked_mul(3).ok_or(NudgeGridSnapError::TickOverflow)?;
        Ok(Some(dotted))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarBeatPosition {
    pub bar: u64,
    pub beat: u64,
    pub tick_in_beat: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterSegment {
    pub start_bar: u64,
    pub start_tick: u64,
    pub signature: TimeSignature,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeterMap {
    segments: BTreeMap<u64, MeterSegment>,
}

impl MeterMap {
    pub fn from_segments(
        ppq: u64,
        entries: &[(u64, TimeSignature)],
    ) -> Result<Self, NudgeGridSnapError> {
        validate_ppq(ppq)?;
        if entries.is_empty() {
            return Err(NudgeGridSnapError::EmptyMeterMap);
        }
        let mut segments = BTreeMap::new();
        let mut prev_bar = 0_u64;
        let mut current_tick = 0_u64;
        let mut prev_sig: Option<TimeSignature> = None;
        for (idx, (bar, sig)) in entries.iter().enumerate() {
            if *bar == 0 {
                return Err(NudgeGridSnapError::InvalidBarPosition(*bar));
            }
            if idx == 0 {
                if *bar != 1 {
                    return Err(NudgeGridSnapError::InvalidBarPosition(*bar));
                }
                current_tick = 0;
            } else {
                if *bar <= prev_bar {
                    return Err(NudgeGridSnapError::NonMonotonicMeterMap);
                }
                let bars_elapsed = bar - prev_bar;
                let ps = match prev_sig {
                    Some(s) => s,
                    None => return Err(NudgeGridSnapError::EmptyMeterMap),
                };
                let delta = bars_elapsed
                    .checked_mul(ps.bar_ticks(ppq)?)
                    .ok_or(NudgeGridSnapError::TickOverflow)?;
                current_tick = current_tick
                    .checked_add(delta)
                    .ok_or(NudgeGridSnapError::TickOverflow)?;
            }
            let seg = MeterSegment {
                start_bar: *bar,
                start_tick: current_tick,
                signature: *sig,
            };
            segments.insert(current_tick, seg);
            prev_bar = *bar;
            prev_sig = Some(*sig);
        }
        Ok(Self { segments })
    }

    pub fn single(ppq: u64, signature: TimeSignature) -> Result<Self, NudgeGridSnapError> {
        Self::from_segments(ppq, &[(1, signature)])
    }

    pub fn segment_for_tick(&self, tick: u64) -> Result<MeterSegment, NudgeGridSnapError> {
        match self.segments.range(..=tick).next_back() {
            Some((_, seg)) => Ok(*seg),
            None => Err(NudgeGridSnapError::EmptyMeterMap),
        }
    }

    pub fn bar_origin_for_tick(
        &self,
        ppq: u64,
        tick: u64,
    ) -> Result<(u64, u64, TimeSignature), NudgeGridSnapError> {
        let seg = self.segment_for_tick(tick)?;
        let bar_len = seg.signature.bar_ticks(ppq)?;
        let offset = tick
            .checked_sub(seg.start_tick)
            .ok_or(NudgeGridSnapError::TickUnderflow)?;
        let bars_from_seg = offset / bar_len;
        let origin_tick = seg
            .start_tick
            .checked_add(
                bars_from_seg
                    .checked_mul(bar_len)
                    .ok_or(NudgeGridSnapError::TickOverflow)?,
            )
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let bar_index = seg
            .start_bar
            .checked_add(bars_from_seg)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        Ok((bar_index, origin_tick, seg.signature))
    }

    pub fn bar_beat_for_tick(
        &self,
        ppq: u64,
        tick: u64,
    ) -> Result<BarBeatPosition, NudgeGridSnapError> {
        let (bar, bar_origin, sig) = self.bar_origin_for_tick(ppq, tick)?;
        let beat_len = sig.beat_ticks(ppq)?;
        let within_bar = tick
            .checked_sub(bar_origin)
            .ok_or(NudgeGridSnapError::TickUnderflow)?;
        let beat = (within_bar / beat_len)
            .checked_add(1)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let tick_in_beat = within_bar % beat_len;
        Ok(BarBeatPosition {
            bar,
            beat,
            tick_in_beat,
        })
    }

    pub fn tick_for_bar_beat(
        &self,
        ppq: u64,
        pos: BarBeatPosition,
    ) -> Result<u64, NudgeGridSnapError> {
        if pos.bar == 0 {
            return Err(NudgeGridSnapError::InvalidBarPosition(pos.bar));
        }
        let mut chosen: Option<MeterSegment> = None;
        for seg in self.segments.values() {
            if seg.start_bar <= pos.bar {
                chosen = Some(*seg);
            } else {
                break;
            }
        }
        let seg = match chosen {
            Some(s) => s,
            None => return Err(NudgeGridSnapError::EmptyMeterMap),
        };
        let bar_len = seg.signature.bar_ticks(ppq)?;
        let beat_len = seg.signature.beat_ticks(ppq)?;
        let bars_after = pos.bar - seg.start_bar;
        let beat_offset = pos.beat.saturating_sub(1);
        let bar_delta = bars_after
            .checked_mul(bar_len)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let beat_delta = beat_offset
            .checked_mul(beat_len)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        seg.start_tick
            .checked_add(bar_delta)
            .and_then(|v| v.checked_add(beat_delta))
            .and_then(|v| v.checked_add(pos.tick_in_beat))
            .ok_or(NudgeGridSnapError::TickOverflow)
    }

    pub fn segments(&self) -> Vec<MeterSegment> {
        self.segments.values().copied().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapMode {
    Off,
    Absolute,
    Relative,
    Adaptive,
    ZeroCrossingHint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapPolarity {
    Nearest,
    Floor,
    Ceil,
    TowardOrigin,
    AwayFromOrigin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapAnchorPolicy {
    ClipStart,
    ClipEnd,
    ClipCenter,
    NearestEdge,
    SyncPoint,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapTargetKind {
    BarLine,
    BeatLine,
    StraightGrid,
    TripletSubdivision,
    DottedSubdivision,
    DoubleDottedSubdivision,
    Marker,
    Playhead,
    RegionStart,
    RegionEnd,
    Transient,
    NoteOnset,
}

impl SnapTargetKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BarLine => "小节线",
            Self::BeatLine => "拍线",
            Self::StraightGrid => "常规网格",
            Self::TripletSubdivision => "三连音细分",
            Self::DottedSubdivision => "附点细分",
            Self::DoubleDottedSubdivision => "双附点细分",
            Self::Marker => "标记点",
            Self::Playhead => "播放头",
            Self::RegionStart => "片段起点",
            Self::RegionEnd => "片段终点",
            Self::Transient => "瞬态点",
            Self::NoteOnset => "音符起始点",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GridLayerKind {
    BarLine,
    BeatLine,
    Straight,
    Triplet,
    Dotted,
    DoubleDotted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MagneticZone {
    pub capture_radius_ticks: u64,
    pub release_radius_ticks: u64,
    pub strength_permille: u16,
}

impl MagneticZone {
    pub fn new(
        capture_radius_ticks: u64,
        release_radius_ticks: u64,
        strength_permille: u16,
    ) -> Result<Self, NudgeGridSnapError> {
        if strength_permille > MAX_STRENGTH_PERMILLE {
            return Err(NudgeGridSnapError::InvalidStrengthPermille(
                strength_permille,
            ));
        }
        if capture_radius_ticks > release_radius_ticks {
            return Err(NudgeGridSnapError::InvalidMagneticRadius {
                capture: capture_radius_ticks,
                release: release_radius_ticks,
            });
        }
        Ok(Self {
            capture_radius_ticks,
            release_radius_ticks,
            strength_permille,
        })
    }

    pub fn hard_lock(radius_ticks: u64) -> Self {
        Self {
            capture_radius_ticks: radius_ticks,
            release_radius_ticks: radius_ticks.saturating_add(radius_ticks / 4),
            strength_permille: MAX_STRENGTH_PERMILLE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapPriorityRule {
    weights: BTreeMap<SnapTargetKind, u32>,
}

impl SnapPriorityRule {
    pub fn default_rules() -> Self {
        let mut weights = BTreeMap::new();
        weights.insert(SnapTargetKind::BarLine, 100);
        weights.insert(SnapTargetKind::Playhead, 95);
        weights.insert(SnapTargetKind::Marker, 90);
        weights.insert(SnapTargetKind::BeatLine, 80);
        weights.insert(SnapTargetKind::RegionStart, 70);
        weights.insert(SnapTargetKind::RegionEnd, 70);
        weights.insert(SnapTargetKind::StraightGrid, 60);
        weights.insert(SnapTargetKind::TripletSubdivision, 55);
        weights.insert(SnapTargetKind::DottedSubdivision, 50);
        weights.insert(SnapTargetKind::DoubleDottedSubdivision, 45);
        weights.insert(SnapTargetKind::Transient, 40);
        weights.insert(SnapTargetKind::NoteOnset, 35);
        Self { weights }
    }

    pub fn set_weight(&mut self, kind: SnapTargetKind, weight: u32) {
        self.weights.insert(kind, weight);
    }

    pub fn weight_of(&self, kind: SnapTargetKind) -> u32 {
        match self.weights.get(&kind) {
            Some(v) => *v,
            None => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapPolicy {
    pub mode: SnapMode,
    pub polarity: SnapPolarity,
    pub anchor: SnapAnchorPolicy,
    pub division: GridDivision,
    pub swing_permille: u16,
    pub magnetic: MagneticZone,
    pub enable_triplet_layer: bool,
    pub enable_dotted_layer: bool,
    pub enable_double_dotted_layer: bool,
    pub allow_bar_crossing: bool,
    pub tie_break_tolerance_ticks: u64,
    pub priorities: SnapPriorityRule,
}

impl SnapPolicy {
    pub fn validate(&self) -> Result<(), NudgeGridSnapError> {
        if !(MIN_SWING_PERMILLE..=MAX_SWING_PERMILLE).contains(&self.swing_permille) {
            return Err(NudgeGridSnapError::InvalidSwingPermille(
                self.swing_permille,
            ));
        }
        let _ = self.division.modifier.ratio()?;
        let _ = MagneticZone::new(
            self.magnetic.capture_radius_ticks,
            self.magnetic.release_radius_ticks,
            self.magnetic.strength_permille,
        )?;
        Ok(())
    }

    pub fn straight_sixteenth() -> Self {
        Self {
            mode: SnapMode::Absolute,
            polarity: SnapPolarity::Nearest,
            anchor: SnapAnchorPolicy::ClipStart,
            division: GridDivision::straight(NoteValue::Sixteenth),
            swing_permille: 500,
            magnetic: MagneticZone::hard_lock(120),
            enable_triplet_layer: false,
            enable_dotted_layer: false,
            enable_double_dotted_layer: false,
            allow_bar_crossing: true,
            tie_break_tolerance_ticks: 4,
            priorities: SnapPriorityRule::default_rules(),
        }
    }

    pub fn triplet_eighth() -> Self {
        Self {
            mode: SnapMode::Absolute,
            polarity: SnapPolarity::Nearest,
            anchor: SnapAnchorPolicy::ClipStart,
            division: GridDivision::triplet(NoteValue::Eighth),
            swing_permille: 500,
            magnetic: MagneticZone::hard_lock(160),
            enable_triplet_layer: true,
            enable_dotted_layer: false,
            enable_double_dotted_layer: false,
            allow_bar_crossing: false,
            tie_break_tolerance_ticks: 4,
            priorities: SnapPriorityRule::default_rules(),
        }
    }

    pub fn dotted_eighth() -> Self {
        Self {
            mode: SnapMode::Absolute,
            polarity: SnapPolarity::Nearest,
            anchor: SnapAnchorPolicy::ClipStart,
            division: GridDivision::dotted(NoteValue::Eighth),
            swing_permille: 500,
            magnetic: MagneticZone::hard_lock(180),
            enable_triplet_layer: false,
            enable_dotted_layer: true,
            enable_double_dotted_layer: false,
            allow_bar_crossing: false,
            tie_break_tolerance_ticks: 4,
            priorities: SnapPriorityRule::default_rules(),
        }
    }

    pub fn dual_triplet_dotted_magnet() -> Self {
        Self {
            mode: SnapMode::Absolute,
            polarity: SnapPolarity::Nearest,
            anchor: SnapAnchorPolicy::ClipStart,
            division: GridDivision::straight(NoteValue::Sixteenth),
            swing_permille: 500,
            magnetic: MagneticZone::hard_lock(96),
            enable_triplet_layer: true,
            enable_dotted_layer: true,
            enable_double_dotted_layer: false,
            allow_bar_crossing: false,
            tie_break_tolerance_ticks: 6,
            priorities: SnapPriorityRule::default_rules(),
        }
    }

    pub fn relative_bar_nudge() -> Self {
        Self {
            mode: SnapMode::Relative,
            polarity: SnapPolarity::Nearest,
            anchor: SnapAnchorPolicy::ClipStart,
            division: GridDivision::straight(NoteValue::Quarter),
            swing_permille: 500,
            magnetic: MagneticZone::hard_lock(240),
            enable_triplet_layer: false,
            enable_dotted_layer: false,
            enable_double_dotted_layer: false,
            allow_bar_crossing: true,
            tie_break_tolerance_ticks: 4,
            priorities: SnapPriorityRule::default_rules(),
        }
    }

    pub fn swing_shuffle_feel() -> Self {
        Self {
            mode: SnapMode::Absolute,
            polarity: SnapPolarity::Nearest,
            anchor: SnapAnchorPolicy::ClipStart,
            division: GridDivision::straight(NoteValue::Eighth),
            swing_permille: 667,
            magnetic: MagneticZone::hard_lock(140),
            enable_triplet_layer: true,
            enable_dotted_layer: false,
            enable_double_dotted_layer: false,
            allow_bar_crossing: false,
            tie_break_tolerance_ticks: 4,
            priorities: SnapPriorityRule::default_rules(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridTickPoint {
    pub tick: u64,
    pub layers: BTreeSet<GridLayerKind>,
    pub primary_kind: SnapTargetKind,
    pub subdivision_index: u64,
    pub swing_applied: bool,
}

fn layer_to_target_kind(layer: GridLayerKind) -> SnapTargetKind {
    match layer {
        GridLayerKind::BarLine => SnapTargetKind::BarLine,
        GridLayerKind::BeatLine => SnapTargetKind::BeatLine,
        GridLayerKind::Straight => SnapTargetKind::StraightGrid,
        GridLayerKind::Triplet => SnapTargetKind::TripletSubdivision,
        GridLayerKind::Dotted => SnapTargetKind::DottedSubdivision,
        GridLayerKind::DoubleDotted => SnapTargetKind::DoubleDottedSubdivision,
    }
}

fn insert_grid_point(
    map: &mut BTreeMap<u64, GridTickPoint>,
    tick: u64,
    layer: GridLayerKind,
    subdivision_index: u64,
    swing_applied: bool,
    priorities: &SnapPriorityRule,
) -> Result<(), NudgeGridSnapError> {
    let kind = layer_to_target_kind(layer);
    if let Some(existing) = map.get_mut(&tick) {
        existing.layers.insert(layer);
        if priorities.weight_of(kind) > priorities.weight_of(existing.primary_kind) {
            existing.primary_kind = kind;
        }
        existing.swing_applied = existing.swing_applied || swing_applied;
        return Ok(());
    }
    if map.len() >= MAX_GRID_POINTS_PER_WINDOW {
        return Err(NudgeGridSnapError::WindowTooDense {
            max_points: MAX_GRID_POINTS_PER_WINDOW,
        });
    }
    let mut layers = BTreeSet::new();
    layers.insert(layer);
    map.insert(
        tick,
        GridTickPoint {
            tick,
            layers,
            primary_kind: kind,
            subdivision_index,
            swing_applied,
        },
    );
    Ok(())
}

fn apply_swing_to_step(
    base_tick: u64,
    sub_index: u64,
    step_ticks: u64,
    swing_permille: u16,
) -> (u64, bool) {
    if swing_permille == MIN_SWING_PERMILLE || sub_index % 2 == 0 {
        return (base_tick, false);
    }
    let delta_permille = u64::from(swing_permille - MIN_SWING_PERMILLE);
    let pair_ticks = step_ticks.saturating_mul(2);
    let shift = pair_ticks.saturating_mul(delta_permille) / 1000;
    (base_tick.saturating_add(shift), shift > 0)
}

fn populate_rational_layer(
    map: &mut BTreeMap<u64, GridTickPoint>,
    origin_tick: u64,
    limit_tick: u64,
    window_start: u64,
    window_end: u64,
    step: RationalTick,
    layer: GridLayerKind,
    swing_permille: u16,
    priorities: &SnapPriorityRule,
) -> Result<(), NudgeGridSnapError> {
    if step.whole == 0 && step.rem == 0 {
        return Err(NudgeGridSnapError::InvalidRatio {
            numerator: 0,
            denominator: 1,
        });
    }
    let approx_step = step.nearest_tick_u64()?.max(1);
    let mut idx = 0_u64;
    loop {
        let offset = step.mul_u64(idx)?;
        let raw_rel = offset.nearest_tick_u64()?;
        let raw_tick = origin_tick
            .checked_add(raw_rel)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        if raw_tick > limit_tick {
            break;
        }
        let (final_tick, swung) = if layer == GridLayerKind::Straight {
            apply_swing_to_step(raw_tick, idx, approx_step, swing_permille)
        } else {
            (raw_tick, false)
        };
        if final_tick >= window_start && final_tick <= window_end && final_tick <= limit_tick {
            insert_grid_point(map, final_tick, layer, idx, swung, priorities)?;
        }
        idx = idx.checked_add(1).ok_or(NudgeGridSnapError::TickOverflow)?;
        if idx > MAX_GRID_POINTS_PER_WINDOW as u64 {
            return Err(NudgeGridSnapError::WindowTooDense {
                max_points: MAX_GRID_POINTS_PER_WINDOW,
            });
        }
    }
    Ok(())
}

pub fn build_grid_points_in_window(
    ppq: u64,
    meter_map: &MeterMap,
    policy: &SnapPolicy,
    window_start: u64,
    window_end: u64,
) -> Result<Vec<GridTickPoint>, NudgeGridSnapError> {
    validate_ppq(ppq)?;
    policy.validate()?;
    if window_start > window_end {
        return Err(NudgeGridSnapError::InvalidWindowRange {
            start_tick: window_start,
            end_tick: window_end,
        });
    }
    let mut map: BTreeMap<u64, GridTickPoint> = BTreeMap::new();
    let (_, mut bar_origin, mut sig) = meter_map.bar_origin_for_tick(ppq, window_start)?;
    let straight_step = GridDivision::straight(policy.division.value).step_ticks_rational(ppq)?;
    let triplet_step = GridDivision::triplet(policy.division.value).step_ticks_rational(ppq)?;
    let dotted_step = GridDivision::dotted(policy.division.value).step_ticks_rational(ppq)?;
    let double_dotted_step = GridDivision::new(policy.division.value, RhythmModifier::DoubleDotted)
        .step_ticks_rational(ppq)?;

    while bar_origin <= window_end {
        let bar_len = sig.bar_ticks(ppq)?;
        let beat_len = sig.beat_ticks(ppq)?;
        let bar_end = bar_origin
            .checked_add(bar_len)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        let limit_tick = if policy.allow_bar_crossing {
            window_end
        } else {
            bar_end.saturating_sub(1).min(window_end)
        };

        if bar_origin >= window_start && bar_origin <= window_end {
            insert_grid_point(
                &mut map,
                bar_origin,
                GridLayerKind::BarLine,
                0,
                false,
                &policy.priorities,
            )?;
        }

        let mut beat_idx = 0_u64;
        while beat_idx < u64::from(sig.numerator) {
            let beat_tick = bar_origin
                .checked_add(
                    beat_idx
                        .checked_mul(beat_len)
                        .ok_or(NudgeGridSnapError::TickOverflow)?,
                )
                .ok_or(NudgeGridSnapError::TickOverflow)?;
            if beat_tick >= window_start && beat_tick <= window_end {
                insert_grid_point(
                    &mut map,
                    beat_tick,
                    GridLayerKind::BeatLine,
                    beat_idx,
                    false,
                    &policy.priorities,
                )?;
            }
            beat_idx += 1;
        }

        let primary_layer = match policy.division.modifier {
            RhythmModifier::Triplet | RhythmModifier::Sextuplet => GridLayerKind::Triplet,
            RhythmModifier::Dotted => GridLayerKind::Dotted,
            RhythmModifier::DoubleDotted => GridLayerKind::DoubleDotted,
            _ => GridLayerKind::Straight,
        };
        let primary_step = policy.division.step_ticks_rational(ppq)?;
        populate_rational_layer(
            &mut map,
            bar_origin,
            limit_tick,
            window_start,
            window_end,
            primary_step,
            primary_layer,
            policy.swing_permille,
            &policy.priorities,
        )?;

        if policy.enable_triplet_layer && primary_layer != GridLayerKind::Triplet {
            populate_rational_layer(
                &mut map,
                bar_origin,
                limit_tick,
                window_start,
                window_end,
                triplet_step,
                GridLayerKind::Triplet,
                MIN_SWING_PERMILLE,
                &policy.priorities,
            )?;
        }

        if policy.enable_dotted_layer && primary_layer != GridLayerKind::Dotted {
            populate_rational_layer(
                &mut map,
                bar_origin,
                limit_tick,
                window_start,
                window_end,
                dotted_step,
                GridLayerKind::Dotted,
                MIN_SWING_PERMILLE,
                &policy.priorities,
            )?;
        }

        if policy.enable_double_dotted_layer && primary_layer != GridLayerKind::DoubleDotted {
            populate_rational_layer(
                &mut map,
                bar_origin,
                limit_tick,
                window_start,
                window_end,
                double_dotted_step,
                GridLayerKind::DoubleDotted,
                MIN_SWING_PERMILLE,
                &policy.priorities,
            )?;
        }

        if policy.division.modifier != RhythmModifier::Straight
            && !policy.enable_triplet_layer
            && !policy.enable_dotted_layer
        {
            let _ = straight_step;
        }

        if bar_end > window_end {
            break;
        }
        let (_, next_origin, next_sig) = meter_map.bar_origin_for_tick(ppq, bar_end)?;
        bar_origin = next_origin;
        sig = next_sig;
    }

    Ok(map.into_values().collect())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapCandidate {
    pub tick: u64,
    pub kind: SnapTargetKind,
    pub label_zh: String,
    pub layers: BTreeSet<GridLayerKind>,
}

impl SnapCandidate {
    pub fn from_grid_point(point: &GridTickPoint) -> Self {
        Self {
            tick: point.tick,
            kind: point.primary_kind,
            label_zh: point.primary_kind.label_zh().to_string(),
            layers: point.layers.clone(),
        }
    }

    pub fn external(tick: u64, kind: SnapTargetKind, label_zh: &str) -> Self {
        Self {
            tick,
            kind,
            label_zh: label_zh.to_string(),
            layers: BTreeSet::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapResult {
    pub raw_tick: u64,
    pub snapped_tick: u64,
    pub delta_ticks: i128,
    pub did_snap: bool,
    pub matched_kind: Option<SnapTargetKind>,
    pub matched_layers: BTreeSet<GridLayerKind>,
    pub hysteresis_held: bool,
    pub applied_strength_permille: u16,
    pub reason_zh: String,
}

fn candidate_allowed_by_polarity(
    raw_tick: u64,
    candidate_tick: u64,
    polarity: SnapPolarity,
) -> bool {
    match polarity {
        SnapPolarity::Nearest => true,
        SnapPolarity::Floor => candidate_tick <= raw_tick,
        SnapPolarity::Ceil => candidate_tick >= raw_tick,
        SnapPolarity::TowardOrigin => candidate_tick <= raw_tick,
        SnapPolarity::AwayFromOrigin => candidate_tick >= raw_tick,
    }
}

fn apply_magnetic_strength(raw_tick: u64, target_tick: u64, strength_permille: u16) -> u64 {
    if strength_permille == MAX_STRENGTH_PERMILLE {
        return target_tick;
    }
    if strength_permille == 0 {
        return raw_tick;
    }
    let diff = i128::from(target_tick) - i128::from(raw_tick);
    let pulled = (diff * i128::from(strength_permille)) / i128::from(MAX_STRENGTH_PERMILLE);
    let result = i128::from(raw_tick) + pulled;
    if result < 0 { 0 } else { result as u64 }
}

pub fn adaptive_division_for_zoom(
    ticks_per_pixel: f64,
) -> Result<GridDivision, NudgeGridSnapError> {
    if !ticks_per_pixel.is_finite() || ticks_per_pixel <= 0.0 {
        return Err(NudgeGridSnapError::InvalidZoomScale);
    }
    let value = if ticks_per_pixel <= 4.0 {
        NoteValue::SixtyFourth
    } else if ticks_per_pixel <= 10.0 {
        NoteValue::ThirtySecond
    } else if ticks_per_pixel <= 24.0 {
        NoteValue::Sixteenth
    } else if ticks_per_pixel <= 60.0 {
        NoteValue::Eighth
    } else if ticks_per_pixel <= 160.0 {
        NoteValue::Quarter
    } else if ticks_per_pixel <= 400.0 {
        NoteValue::Half
    } else {
        NoteValue::Whole
    };
    Ok(GridDivision::straight(value))
}

pub fn resolve_snap_against_candidates(
    raw_tick: u64,
    policy: &SnapPolicy,
    candidates: &[SnapCandidate],
    previous_locked_tick: Option<u64>,
    relative_phase_offset: i128,
) -> Result<SnapResult, NudgeGridSnapError> {
    policy.validate()?;
    if policy.mode == SnapMode::Off {
        return Ok(SnapResult {
            raw_tick,
            snapped_tick: raw_tick,
            delta_ticks: 0,
            did_snap: false,
            matched_kind: None,
            matched_layers: BTreeSet::new(),
            hysteresis_held: false,
            applied_strength_permille: 0,
            reason_zh: "吸附功能已关闭".to_string(),
        });
    }
    if candidates.is_empty() {
        return Err(NudgeGridSnapError::EmptyCandidates);
    }

    if let Some(prev_tick) = previous_locked_tick {
        let dist_prev = raw_tick.abs_diff(prev_tick);
        if dist_prev <= policy.magnetic.release_radius_ticks {
            let held_target = if policy.mode == SnapMode::Relative {
                let shifted = i128::from(prev_tick) + relative_phase_offset;
                if shifted < 0 { 0 } else { shifted as u64 }
            } else {
                prev_tick
            };
            let snapped =
                apply_magnetic_strength(raw_tick, held_target, policy.magnetic.strength_permille);
            return Ok(SnapResult {
                raw_tick,
                snapped_tick: snapped,
                delta_ticks: i128::from(snapped) - i128::from(raw_tick),
                did_snap: true,
                matched_kind: None,
                matched_layers: BTreeSet::new(),
                hysteresis_held: true,
                applied_strength_permille: policy.magnetic.strength_permille,
                reason_zh: "处于磁吸释放滞后区间内，保持原锁定位置".to_string(),
            });
        }
    }

    let query_tick = if policy.mode == SnapMode::Relative {
        let shifted = i128::from(raw_tick) - relative_phase_offset;
        if shifted < 0 { 0 } else { shifted as u64 }
    } else {
        raw_tick
    };

    let mut best: Option<(&SnapCandidate, u64, u32)> = None;
    for cand in candidates {
        if !candidate_allowed_by_polarity(query_tick, cand.tick, policy.polarity) {
            continue;
        }
        let dist = query_tick.abs_diff(cand.tick);
        if dist > policy.magnetic.capture_radius_ticks {
            continue;
        }
        let weight = policy.priorities.weight_of(cand.kind);
        match best {
            None => best = Some((cand, dist, weight)),
            Some((best_cand, best_dist, best_weight)) => {
                let within_tie = dist.abs_diff(best_dist) <= policy.tie_break_tolerance_ticks;
                if (within_tie && weight > best_weight)
                    || (!within_tie && dist < best_dist)
                    || (dist == best_dist && weight == best_weight && cand.tick < best_cand.tick)
                {
                    best = Some((cand, dist, weight));
                }
            }
        }
    }

    let (chosen, _, _) = match best {
        Some(v) => v,
        None => {
            return Ok(SnapResult {
                raw_tick,
                snapped_tick: raw_tick,
                delta_ticks: 0,
                did_snap: false,
                matched_kind: None,
                matched_layers: BTreeSet::new(),
                hysteresis_held: false,
                applied_strength_permille: 0,
                reason_zh: "捕获半径内无满足极性与规则的吸附目标".to_string(),
            });
        }
    };

    let target_tick = if policy.mode == SnapMode::Relative {
        let shifted = i128::from(chosen.tick) + relative_phase_offset;
        if shifted < 0 { 0 } else { shifted as u64 }
    } else {
        chosen.tick
    };

    let snapped = apply_magnetic_strength(raw_tick, target_tick, policy.magnetic.strength_permille);
    let reason_zh = if policy.mode == SnapMode::Relative {
        format!("已按相对偏移吸附至{}", chosen.kind.label_zh())
    } else {
        format!("已吸附至{}", chosen.kind.label_zh())
    };

    Ok(SnapResult {
        raw_tick,
        snapped_tick: snapped,
        delta_ticks: i128::from(snapped) - i128::from(raw_tick),
        did_snap: true,
        matched_kind: Some(chosen.kind),
        matched_layers: chosen.layers.clone(),
        hysteresis_held: false,
        applied_strength_permille: policy.magnetic.strength_permille,
        reason_zh,
    })
}

pub fn resolve_snap_in_meter_map(
    ppq: u64,
    meter_map: &MeterMap,
    policy: &SnapPolicy,
    raw_tick: u64,
    extra_candidates: &[SnapCandidate],
    previous_locked_tick: Option<u64>,
    relative_phase_offset: i128,
) -> Result<SnapResult, NudgeGridSnapError> {
    let radius = policy
        .magnetic
        .capture_radius_ticks
        .max(policy.magnetic.release_radius_ticks);
    let win_start = raw_tick.saturating_sub(radius);
    let win_end = raw_tick.saturating_add(radius);
    let points = build_grid_points_in_window(ppq, meter_map, policy, win_start, win_end)?;
    let mut all_candidates = Vec::with_capacity(points.len() + extra_candidates.len());
    for pt in &points {
        all_candidates.push(SnapCandidate::from_grid_point(pt));
    }
    for ex in extra_candidates {
        all_candidates.push(ex.clone());
    }
    resolve_snap_against_candidates(
        raw_tick,
        policy,
        &all_candidates,
        previous_locked_tick,
        relative_phase_offset,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NudgeDirection {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NudgeUnit {
    CurrentGrid,
    ExplicitDivision(GridDivision),
    Tick(u64),
    Frame { sample_rate_hz: u32, frames: u64 },
    Millisecond { sample_rate_hz: u32, ms: u64 },
    Bar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeConfig {
    pub unit: NudgeUnit,
    pub step_count: u64,
    pub tempo_bpm_millihz: u32,
    pub snap_after_nudge: Option<SnapPolicy>,
    pub allow_negative_clamp_zero: bool,
    pub respect_locked_clips: bool,
    pub prevent_overlap_in_track: bool,
    pub track_bounds: Option<(u64, u64)>,
}

impl NudgeConfig {
    pub fn for_division(division: GridDivision, step_count: u64) -> Self {
        Self {
            unit: NudgeUnit::ExplicitDivision(division),
            step_count,
            tempo_bpm_millihz: 120000,
            snap_after_nudge: None,
            allow_negative_clamp_zero: true,
            respect_locked_clips: true,
            prevent_overlap_in_track: false,
            track_bounds: None,
        }
    }

    pub fn validate(&self) -> Result<(), NudgeGridSnapError> {
        if self.step_count == 0 {
            return Err(NudgeGridSnapError::InvalidStepCount(self.step_count));
        }
        if let Some((start, end)) = self.track_bounds
            && start > end
        {
            return Err(NudgeGridSnapError::InvalidTrackBounds {
                start_tick: start,
                end_tick: end,
            });
        }
        match self.unit {
            NudgeUnit::Frame { sample_rate_hz, .. }
            | NudgeUnit::Millisecond { sample_rate_hz, .. } => {
                if sample_rate_hz == 0 {
                    return Err(NudgeGridSnapError::InvalidSampleRate(sample_rate_hz));
                }
            }
            NudgeUnit::ExplicitDivision(div) => {
                let _ = div.modifier.ratio()?;
            }
            _ => {}
        }
        if let Some(policy) = &self.snap_after_nudge {
            policy.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeClipInput {
    pub clip_id: u64,
    pub track_id: u64,
    pub start_tick: u64,
    pub length_ticks: u64,
    pub sync_offset_ticks: u64,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeClipResult {
    pub clip_id: u64,
    pub track_id: u64,
    pub before_start_tick: u64,
    pub after_start_tick: u64,
    pub applied_delta_ticks: i128,
    pub inverse_delta_ticks: i128,
    pub clamped_to_bounds: bool,
    pub skipped_locked: bool,
    pub snapped_after: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeBatchReport {
    pub results: Vec<NudgeClipResult>,
    pub skipped_locked_ids: BTreeSet<u64>,
    pub moved_count: usize,
    pub clamped_count: usize,
    pub total_abs_delta_ticks: u128,
    pub checksum_fnv1a64: u64,
}

fn compute_nudge_magnitude_ticks(
    ppq: u64,
    meter_map: &MeterMap,
    config: &NudgeConfig,
    reference_tick: u64,
    active_division: GridDivision,
) -> Result<u64, NudgeGridSnapError> {
    let single = match config.unit {
        NudgeUnit::CurrentGrid => active_division.step_ticks(ppq)?,
        NudgeUnit::ExplicitDivision(div) => div.step_ticks(ppq)?,
        NudgeUnit::Tick(ticks) => ticks,
        NudgeUnit::Bar => {
            let seg = meter_map.segment_for_tick(reference_tick)?;
            seg.signature.bar_ticks(ppq)?
        }
        NudgeUnit::Frame {
            sample_rate_hz,
            frames,
        } => {
            let bpm_milli = u128::from(config.tempo_bpm_millihz.max(1));
            let numerator = u128::from(frames)
                .checked_mul(u128::from(ppq))
                .and_then(|v| v.checked_mul(bpm_milli))
                .ok_or(NudgeGridSnapError::TickOverflow)?;
            let denom = u128::from(sample_rate_hz)
                .checked_mul(60_000)
                .ok_or(NudgeGridSnapError::TickOverflow)?;
            mul_div_round_nearest(numerator, 1, denom)?
        }
        NudgeUnit::Millisecond { sample_rate_hz, ms } => {
            let _ = sample_rate_hz;
            let bpm_milli = u128::from(config.tempo_bpm_millihz.max(1));
            let numerator = u128::from(ms)
                .checked_mul(u128::from(ppq))
                .and_then(|v| v.checked_mul(bpm_milli))
                .ok_or(NudgeGridSnapError::TickOverflow)?;
            let denom = 60_000_000_u128;
            mul_div_round_nearest(numerator, 1, denom)?
        }
    };
    single
        .checked_mul(config.step_count)
        .ok_or(NudgeGridSnapError::TickOverflow)
}

fn fnv1a_update_u64(state: u64, value: u64) -> u64 {
    let mut hash = state;
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn plan_nudge_single(
    ppq: u64,
    meter_map: &MeterMap,
    active_division: GridDivision,
    config: &NudgeConfig,
    direction: NudgeDirection,
    clip: &NudgeClipInput,
) -> Result<NudgeClipResult, NudgeGridSnapError> {
    validate_ppq(ppq)?;
    config.validate()?;
    if clip.locked {
        if config.respect_locked_clips {
            return Ok(NudgeClipResult {
                clip_id: clip.clip_id,
                track_id: clip.track_id,
                before_start_tick: clip.start_tick,
                after_start_tick: clip.start_tick,
                applied_delta_ticks: 0,
                inverse_delta_ticks: 0,
                clamped_to_bounds: false,
                skipped_locked: true,
                snapped_after: false,
            });
        }
        return Err(NudgeGridSnapError::ClipLocked(clip.clip_id));
    }

    let magnitude =
        compute_nudge_magnitude_ticks(ppq, meter_map, config, clip.start_tick, active_division)?;
    let signed_delta = match direction {
        NudgeDirection::Left => -i128::from(magnitude),
        NudgeDirection::Right => i128::from(magnitude),
    };
    let raw_target = i128::from(clip.start_tick)
        .checked_add(signed_delta)
        .ok_or(NudgeGridSnapError::TickOverflow)?;

    let mut clamped = false;
    let mut after_tick = if raw_target < 0 {
        if config.allow_negative_clamp_zero {
            clamped = true;
            0_u64
        } else {
            return Err(NudgeGridSnapError::TickUnderflow);
        }
    } else {
        u64::try_from(raw_target).map_err(|_| NudgeGridSnapError::TickOverflow)?
    };

    if let Some((min_tick, max_tick)) = config.track_bounds {
        if after_tick < min_tick {
            after_tick = min_tick;
            clamped = true;
        }
        let max_start = max_tick.saturating_sub(clip.length_ticks);
        if after_tick > max_start {
            after_tick = max_start;
            clamped = true;
        }
    }

    let mut snapped_after = false;
    if let Some(policy) = &config.snap_after_nudge {
        let res = resolve_snap_in_meter_map(ppq, meter_map, policy, after_tick, &[], None, 0)?;
        if res.did_snap {
            after_tick = res.snapped_tick;
            snapped_after = true;
        }
    }

    let applied_delta = i128::from(after_tick) - i128::from(clip.start_tick);
    Ok(NudgeClipResult {
        clip_id: clip.clip_id,
        track_id: clip.track_id,
        before_start_tick: clip.start_tick,
        after_start_tick: after_tick,
        applied_delta_ticks: applied_delta,
        inverse_delta_ticks: -applied_delta,
        clamped_to_bounds: clamped,
        skipped_locked: false,
        snapped_after,
    })
}

pub fn plan_nudge_batch(
    ppq: u64,
    meter_map: &MeterMap,
    active_division: GridDivision,
    config: &NudgeConfig,
    direction: NudgeDirection,
    clips: &[NudgeClipInput],
) -> Result<NudgeBatchReport, NudgeGridSnapError> {
    validate_ppq(ppq)?;
    config.validate()?;
    let mut seen_ids = BTreeSet::new();
    let mut results = Vec::with_capacity(clips.len());
    let mut skipped_locked_ids = BTreeSet::new();
    let mut moved_count = 0_usize;
    let mut clamped_count = 0_usize;
    let mut total_abs_delta_ticks = 0_u128;
    let mut hash = FNV_OFFSET_BASIS;
    let mut per_track: BTreeMap<u64, Vec<(u64, u64, u64)>> = BTreeMap::new();

    for clip in clips {
        if !seen_ids.insert(clip.clip_id) {
            return Err(NudgeGridSnapError::DuplicateClipId(clip.clip_id));
        }
        let item = plan_nudge_single(ppq, meter_map, active_division, config, direction, clip)?;
        if item.skipped_locked {
            skipped_locked_ids.insert(item.clip_id);
        } else if item.applied_delta_ticks != 0 {
            moved_count += 1;
            total_abs_delta_ticks = total_abs_delta_ticks
                .checked_add(item.applied_delta_ticks.unsigned_abs())
                .ok_or(NudgeGridSnapError::TickOverflow)?;
        }
        if item.clamped_to_bounds {
            clamped_count += 1;
        }
        let end_tick = item
            .after_start_tick
            .checked_add(clip.length_ticks)
            .ok_or(NudgeGridSnapError::TickOverflow)?;
        per_track.entry(item.track_id).or_default().push((
            item.after_start_tick,
            end_tick,
            item.clip_id,
        ));
        hash = fnv1a_update_u64(hash, item.clip_id);
        hash = fnv1a_update_u64(hash, item.after_start_tick);
        results.push(item);
    }

    if config.prevent_overlap_in_track {
        for (track_id, mut spans) in per_track {
            spans.sort_by_key(|(s, e, id)| (*s, *e, *id));
            let mut idx = 1_usize;
            while idx < spans.len() {
                let (_, prev_end, prev_id) = spans[idx - 1];
                let (cur_start, _, cur_id) = spans[idx];
                if cur_start < prev_end {
                    return Err(NudgeGridSnapError::TrackOverlapDetected {
                        track_id,
                        first_clip_id: prev_id,
                        second_clip_id: cur_id,
                    });
                }
                idx += 1;
            }
        }
    }

    Ok(NudgeBatchReport {
        results,
        skipped_locked_ids,
        moved_count,
        clamped_count,
        total_abs_delta_ticks,
        checksum_fnv1a64: hash,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PpqCompatibilityEntry {
    pub division: GridDivision,
    pub label_zh: String,
    pub exact_integer: bool,
    pub step_ticks_rounded: u64,
    pub rational_rem: u64,
    pub rational_den: u64,
}

pub fn ppq_compatibility_report(
    ppq: u64,
) -> Result<Vec<PpqCompatibilityEntry>, NudgeGridSnapError> {
    validate_ppq(ppq)?;
    let divisions = [
        GridDivision::straight(NoteValue::Quarter),
        GridDivision::straight(NoteValue::Eighth),
        GridDivision::straight(NoteValue::Sixteenth),
        GridDivision::straight(NoteValue::ThirtySecond),
        GridDivision::triplet(NoteValue::Quarter),
        GridDivision::triplet(NoteValue::Eighth),
        GridDivision::triplet(NoteValue::Sixteenth),
        GridDivision::dotted(NoteValue::Quarter),
        GridDivision::dotted(NoteValue::Eighth),
        GridDivision::dotted(NoteValue::Sixteenth),
    ];
    let mut out = Vec::with_capacity(divisions.len());
    for division in divisions {
        let rat = division.step_ticks_rational(ppq)?;
        out.push(PpqCompatibilityEntry {
            division,
            label_zh: division.label_zh(),
            exact_integer: rat.is_exact_integer(),
            step_ticks_rounded: rat.nearest_tick_u64()?,
            rational_rem: rat.rem,
            rational_den: rat.den,
        });
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridDensityMetrics {
    pub total_points: usize,
    pub min_spacing_ticks: u64,
    pub max_spacing_ticks: u64,
    pub average_spacing_ticks: u64,
    pub coincident_points: usize,
    pub triplet_points: usize,
    pub dotted_points: usize,
}

pub fn compute_grid_density_metrics(points: &[GridTickPoint]) -> GridDensityMetrics {
    if points.is_empty() {
        return GridDensityMetrics {
            total_points: 0,
            min_spacing_ticks: 0,
            max_spacing_ticks: 0,
            average_spacing_ticks: 0,
            coincident_points: 0,
            triplet_points: 0,
            dotted_points: 0,
        };
    }
    let mut coincident_points = 0_usize;
    let mut triplet_points = 0_usize;
    let mut dotted_points = 0_usize;
    for pt in points {
        if pt.layers.len() > 1 {
            coincident_points += 1;
        }
        if pt.layers.contains(&GridLayerKind::Triplet) {
            triplet_points += 1;
        }
        if pt.layers.contains(&GridLayerKind::Dotted)
            || pt.layers.contains(&GridLayerKind::DoubleDotted)
        {
            dotted_points += 1;
        }
    }
    if points.len() < 2 {
        return GridDensityMetrics {
            total_points: points.len(),
            min_spacing_ticks: 0,
            max_spacing_ticks: 0,
            average_spacing_ticks: 0,
            coincident_points,
            triplet_points,
            dotted_points,
        };
    }
    let mut min_gap = u64::MAX;
    let mut max_gap = 0_u64;
    let mut total_gap = 0_u128;
    let mut idx = 1_usize;
    while idx < points.len() {
        let gap = points[idx].tick.saturating_sub(points[idx - 1].tick);
        if gap < min_gap {
            min_gap = gap;
        }
        if gap > max_gap {
            max_gap = gap;
        }
        total_gap += u128::from(gap);
        idx += 1;
    }
    let avg = (total_gap / (points.len() - 1) as u128) as u64;
    GridDensityMetrics {
        total_points: points.len(),
        min_spacing_ticks: min_gap,
        max_spacing_ticks: max_gap,
        average_spacing_ticks: avg,
        coincident_points,
        triplet_points,
        dotted_points,
    }
}

pub fn verify_triplet_bar_closure(
    ppq: u64,
    value: NoteValue,
    triplets_per_bar: u64,
) -> Result<bool, NudgeGridSnapError> {
    let step = GridDivision::triplet(value).step_ticks_rational(ppq)?;
    let sum = step.mul_u64(triplets_per_bar)?;
    Ok(sum.is_exact_integer())
}

#[cfg(test)]
mod tests;
