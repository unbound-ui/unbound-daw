use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MIN_NUMERATOR: u8 = 1;
const MAX_NUMERATOR: u8 = 32;
const MAX_SUBDIVISION_DIVISOR: u8 = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeterGridError {
    InvalidNumerator {
        value: u8,
    },
    InvalidDenominator {
        value: u8,
    },
    InvalidPpqn {
        ppqn: u32,
    },
    IndivisibleBeatTicks {
        ppqn: u32,
        denominator: u8,
    },
    EmptyBeatGrouping,
    ZeroBeatGroupSize,
    BeatGroupingSumMismatch {
        expected: u8,
        actual: u16,
    },
    IncompatibleGroupingPreset {
        preset_label: &'static str,
        numerator: u8,
    },
    InvalidBarIndex {
        bar: u64,
    },
    InvalidBeatIndex {
        beat: u8,
        max_beats: u8,
    },
    TickWithinBeatOutOfRange {
        tick: u64,
        beat_ticks: u64,
    },
    DuplicateOrOverlappingMeterChange {
        bar: u64,
    },
    OutOfOrderMeterChange {
        requested_bar: u64,
        last_bar: u64,
    },
    UnalignedMeterChangeTick {
        tick: u64,
        expected_bar_start: u64,
    },
    OutOfOrderMeterChangeTick {
        requested_tick: u64,
        last_tick: u64,
    },
    EmptyTrackId,
    DuplicateTrackId {
        track_id: String,
    },
    TrackNotFound {
        track_id: String,
    },
    InvalidPolyrhythmConfig,
    InvalidPhaseOffset {
        phase_offset_ticks: u64,
        cycle_ticks: u64,
    },
    TickBeforePhaseOffset {
        tick: u64,
        phase_offset_ticks: u64,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidSubdivisionDivisor {
        divisor: u8,
    },
    IndivisibleSubdivisionStep {
        beat_ticks: u64,
        divisor: u8,
    },
    ArithmeticOverflow,
    AlignmentUnreachable,
}

impl fmt::Display for MeterGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNumerator { value } => {
                write!(f, "非法拍号分子：{}，允许范围为 1 至 32", value)
            }
            Self::InvalidDenominator { value } => {
                write!(f, "非法拍号分母：{}，仅允许 1、2、4、8、16 或 32", value)
            }
            Self::InvalidPpqn { ppqn } => {
                write!(f, "非法四分音符分辨率：{}，必须大于 0", ppqn)
            }
            Self::IndivisibleBeatTicks { ppqn, denominator } => {
                write!(
                    f,
                    "四分音符分辨率 {} 无法被拍号分母 {} 整除出整数拍时长",
                    ppqn, denominator
                )
            }
            Self::EmptyBeatGrouping => write!(f, "拍分组模板不能为空"),
            Self::ZeroBeatGroupSize => write!(f, "拍分组模板中的每个分组大小必须大于 0"),
            Self::BeatGroupingSumMismatch { expected, actual } => {
                write!(
                    f,
                    "拍分组总和与拍号分子不匹配：期望 {}，实际 {}",
                    expected, actual
                )
            }
            Self::IncompatibleGroupingPreset {
                preset_label,
                numerator,
            } => {
                write!(
                    f,
                    "分组预设「{}」不适用于分子为 {} 的拍号",
                    preset_label, numerator
                )
            }
            Self::InvalidBarIndex { bar } => {
                write!(f, "非法小节编号：{}，小节编号必须从 1 开始", bar)
            }
            Self::InvalidBeatIndex { beat, max_beats } => {
                write!(
                    f,
                    "非法拍号位置：第 {} 拍，当前小节允许范围为 1 至 {}",
                    beat, max_beats
                )
            }
            Self::TickWithinBeatOutOfRange { tick, beat_ticks } => {
                write!(f, "拍内偏移刻数 {} 超出当前拍总刻数 {}", tick, beat_ticks)
            }
            Self::DuplicateOrOverlappingMeterChange { bar } => {
                write!(f, "第 {} 小节已存在拍号变更，拒绝重叠或重复插入", bar)
            }
            Self::OutOfOrderMeterChange {
                requested_bar,
                last_bar,
            } => {
                write!(
                    f,
                    "拍号变更小节号逆序：请求插入第 {} 小节，但末尾变更已位于第 {} 小节",
                    requested_bar, last_bar
                )
            }
            Self::UnalignedMeterChangeTick {
                tick,
                expected_bar_start,
            } => {
                write!(
                    f,
                    "拍号变更刻数 {} 未对齐至小节起始边界，最近小节起点为 {}",
                    tick, expected_bar_start
                )
            }
            Self::OutOfOrderMeterChangeTick {
                requested_tick,
                last_tick,
            } => {
                write!(
                    f,
                    "拍号变更刻数逆序：请求插入刻数 {}，但末尾变更已位于刻数 {}",
                    requested_tick, last_tick
                )
            }
            Self::EmptyTrackId => write!(f, "轨道标识不能为空"),
            Self::DuplicateTrackId { track_id } => {
                write!(f, "轨道标识「{}」已存在，拒绝重复注册", track_id)
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到指定轨道标识：「{}」", track_id)
            }
            Self::InvalidPolyrhythmConfig => {
                write!(
                    f,
                    "非法复节奏参数：周期脉冲数须在 1 至 32 之间且可整除周期总刻数"
                )
            }
            Self::InvalidPhaseOffset {
                phase_offset_ticks,
                cycle_ticks,
            } => {
                write!(
                    f,
                    "非法相位偏移：{} 必须小于轨道单周期总刻数 {}",
                    phase_offset_ticks, cycle_ticks
                )
            }
            Self::TickBeforePhaseOffset {
                tick,
                phase_offset_ticks,
            } => {
                write!(
                    f,
                    "查询刻数 {} 早于轨道起始相位偏移 {}",
                    tick, phase_offset_ticks
                )
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "非法刻数区间：起始刻数 {} 大于结束刻数 {}",
                    start_tick, end_tick
                )
            }
            Self::InvalidSubdivisionDivisor { divisor } => {
                write!(f, "非法网格细分倍率：{}，允许范围为 1 至 16", divisor)
            }
            Self::IndivisibleSubdivisionStep {
                beat_ticks,
                divisor,
            } => {
                write!(
                    f,
                    "当前拍总刻数 {} 无法被细分倍率 {} 整除",
                    beat_ticks, divisor
                )
            }
            Self::ArithmeticOverflow => write!(f, "时间轴刻数或最小公倍数运算发生整数溢出"),
            Self::AlignmentUnreachable => write!(f, "给定相位偏移下多拍号轨道不存在公共重拍对齐点"),
        }
    }
}

impl Error for MeterGridError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MeterDenominator {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl MeterDenominator {
    pub fn from_u8(value: u8) -> Result<Self, MeterGridError> {
        match value {
            1 => Ok(Self::Whole),
            2 => Ok(Self::Half),
            4 => Ok(Self::Quarter),
            8 => Ok(Self::Eighth),
            16 => Ok(Self::Sixteenth),
            32 => Ok(Self::ThirtySecond),
            _ => Err(MeterGridError::InvalidDenominator { value }),
        }
    }

    pub fn as_u8(self) -> u8 {
        match self {
            Self::Whole => 1,
            Self::Half => 2,
            Self::Quarter => 4,
            Self::Eighth => 8,
            Self::Sixteenth => 16,
            Self::ThirtySecond => 32,
        }
    }

    pub fn beat_ticks(self, ppqn: u32) -> Result<u64, MeterGridError> {
        if ppqn == 0 {
            return Err(MeterGridError::InvalidPpqn { ppqn });
        }
        let whole_ticks = u64::from(ppqn)
            .checked_mul(4)
            .ok_or(MeterGridError::ArithmeticOverflow)?;
        let denom = u64::from(self.as_u8());
        if whole_ticks % denom != 0 {
            return Err(MeterGridError::IndivisibleBeatTicks {
                ppqn,
                denominator: self.as_u8(),
            });
        }
        Ok(whole_ticks / denom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: MeterDenominator,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, MeterGridError> {
        let denom = MeterDenominator::from_u8(denominator)?;
        Self::from_parts(numerator, denom)
    }

    pub fn from_parts(
        numerator: u8,
        denominator: MeterDenominator,
    ) -> Result<Self, MeterGridError> {
        if !(MIN_NUMERATOR..=MAX_NUMERATOR).contains(&numerator) {
            return Err(MeterGridError::InvalidNumerator { value: numerator });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beat_ticks(self, ppqn: u32) -> Result<u64, MeterGridError> {
        self.denominator.beat_ticks(ppqn)
    }

    pub fn bar_ticks(self, ppqn: u32) -> Result<u64, MeterGridError> {
        let beat = self.beat_ticks(ppqn)?;
        beat.checked_mul(u64::from(self.numerator))
            .ok_or(MeterGridError::ArithmeticOverflow)
    }

    pub fn default_grouping(self) -> BeatGroupingTemplate {
        let (preset, groups) = match (self.numerator, self.denominator) {
            (6, MeterDenominator::Eighth) => (BeatGroupingPreset::CompoundTriple, vec![3, 3]),
            (9, MeterDenominator::Eighth) => (BeatGroupingPreset::CompoundTriple, vec![3, 3, 3]),
            (12, MeterDenominator::Eighth) => {
                (BeatGroupingPreset::CompoundTriple, vec![3, 3, 3, 3])
            }
            (5, _) => (BeatGroupingPreset::OddFiveTwoThree, vec![2, 3]),
            (7, _) => (BeatGroupingPreset::OddSevenTwoTwoThree, vec![2, 2, 3]),
            (4, _) => (BeatGroupingPreset::Standard, vec![2, 2]),
            (n, _) if n >= 6 && n % 3 == 0 && self.denominator == MeterDenominator::Eighth => {
                let count = usize::from(n / 3);
                (BeatGroupingPreset::CompoundTriple, vec![3; count])
            }
            (n, _) if n >= 6 && n % 2 == 0 => {
                let count = usize::from(n / 2);
                (BeatGroupingPreset::Standard, vec![2; count])
            }
            (n, _) => (BeatGroupingPreset::Standard, vec![n]),
        };
        BeatGroupingTemplate { groups, preset }
    }

    pub fn format_label(self) -> String {
        format!("{}/{}", self.numerator, self.denominator.as_u8())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeatAccentWeight {
    PrimaryDownbeat,
    SecondaryAccent,
    WeakBeat,
    Subdivision,
}

impl BeatAccentWeight {
    pub fn numeric_weight(self) -> u8 {
        match self {
            Self::PrimaryDownbeat => 100,
            Self::SecondaryAccent => 70,
            Self::WeakBeat => 40,
            Self::Subdivision => 20,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeatGroupingPreset {
    Standard,
    CompoundTriple,
    OddFiveTwoThree,
    OddFiveThreeTwo,
    OddSevenTwoTwoThree,
    OddSevenThreeTwoTwo,
    OddSevenTwoThreeTwo,
    Custom,
}

impl BeatGroupingPreset {
    fn chinese_label(self) -> &'static str {
        match self {
            Self::Standard => "标准分组",
            Self::CompoundTriple => "复拍子三连分组",
            Self::OddFiveTwoThree => "五拍二加三分组",
            Self::OddFiveThreeTwo => "五拍三加二分组",
            Self::OddSevenTwoTwoThree => "七拍二加二加三分组",
            Self::OddSevenThreeTwoTwo => "七拍三加二加二分组",
            Self::OddSevenTwoThreeTwo => "七拍二加三加二分组",
            Self::Custom => "自定义分组",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatGroupingTemplate {
    groups: Vec<u8>,
    preset: BeatGroupingPreset,
}

impl BeatGroupingTemplate {
    pub fn new(groups: Vec<u8>, numerator: u8) -> Result<Self, MeterGridError> {
        if !(MIN_NUMERATOR..=MAX_NUMERATOR).contains(&numerator) {
            return Err(MeterGridError::InvalidNumerator { value: numerator });
        }
        if groups.is_empty() {
            return Err(MeterGridError::EmptyBeatGrouping);
        }
        let mut sum: u16 = 0;
        for &size in &groups {
            if size == 0 {
                return Err(MeterGridError::ZeroBeatGroupSize);
            }
            sum = sum
                .checked_add(u16::from(size))
                .ok_or(MeterGridError::ArithmeticOverflow)?;
        }
        if sum != u16::from(numerator) {
            return Err(MeterGridError::BeatGroupingSumMismatch {
                expected: numerator,
                actual: sum,
            });
        }
        Ok(Self {
            groups,
            preset: BeatGroupingPreset::Custom,
        })
    }

    pub fn from_preset(
        preset: BeatGroupingPreset,
        signature: TimeSignature,
    ) -> Result<Self, MeterGridError> {
        let groups = match preset {
            BeatGroupingPreset::Standard => return Ok(signature.default_grouping()),
            BeatGroupingPreset::CompoundTriple => {
                if signature.numerator >= 6 && signature.numerator % 3 == 0 {
                    vec![3; usize::from(signature.numerator / 3)]
                } else {
                    return Err(MeterGridError::IncompatibleGroupingPreset {
                        preset_label: preset.chinese_label(),
                        numerator: signature.numerator,
                    });
                }
            }
            BeatGroupingPreset::OddFiveTwoThree => {
                if signature.numerator == 5 {
                    vec![2, 3]
                } else {
                    return Err(MeterGridError::IncompatibleGroupingPreset {
                        preset_label: preset.chinese_label(),
                        numerator: signature.numerator,
                    });
                }
            }
            BeatGroupingPreset::OddFiveThreeTwo => {
                if signature.numerator == 5 {
                    vec![3, 2]
                } else {
                    return Err(MeterGridError::IncompatibleGroupingPreset {
                        preset_label: preset.chinese_label(),
                        numerator: signature.numerator,
                    });
                }
            }
            BeatGroupingPreset::OddSevenTwoTwoThree => {
                if signature.numerator == 7 {
                    vec![2, 2, 3]
                } else {
                    return Err(MeterGridError::IncompatibleGroupingPreset {
                        preset_label: preset.chinese_label(),
                        numerator: signature.numerator,
                    });
                }
            }
            BeatGroupingPreset::OddSevenThreeTwoTwo => {
                if signature.numerator == 7 {
                    vec![3, 2, 2]
                } else {
                    return Err(MeterGridError::IncompatibleGroupingPreset {
                        preset_label: preset.chinese_label(),
                        numerator: signature.numerator,
                    });
                }
            }
            BeatGroupingPreset::OddSevenTwoThreeTwo => {
                if signature.numerator == 7 {
                    vec![2, 3, 2]
                } else {
                    return Err(MeterGridError::IncompatibleGroupingPreset {
                        preset_label: preset.chinese_label(),
                        numerator: signature.numerator,
                    });
                }
            }
            BeatGroupingPreset::Custom => {
                return Err(MeterGridError::IncompatibleGroupingPreset {
                    preset_label: preset.chinese_label(),
                    numerator: signature.numerator,
                });
            }
        };
        Ok(Self { groups, preset })
    }

    pub fn groups(&self) -> &[u8] {
        &self.groups
    }

    pub fn preset(&self) -> BeatGroupingPreset {
        self.preset
    }

    pub fn group_start_beats(&self) -> Vec<u8> {
        let mut starts = Vec::with_capacity(self.groups.len());
        let mut cursor: u8 = 1;
        for &size in &self.groups {
            starts.push(cursor);
            cursor = cursor.saturating_add(size);
        }
        starts
    }

    pub fn accent_for_beat(&self, beat_one_based: u8) -> Result<BeatAccentWeight, MeterGridError> {
        let total: u8 = self.groups.iter().copied().sum();
        if beat_one_based == 0 || beat_one_based > total {
            return Err(MeterGridError::InvalidBeatIndex {
                beat: beat_one_based,
                max_beats: total,
            });
        }
        if beat_one_based == 1 {
            return Ok(BeatAccentWeight::PrimaryDownbeat);
        }
        let mut cursor: u8 = 1;
        for &size in &self.groups {
            if beat_one_based == cursor {
                return Ok(BeatAccentWeight::SecondaryAccent);
            }
            cursor = cursor.saturating_add(size);
        }
        Ok(BeatAccentWeight::WeakBeat)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeterSpec {
    pub signature: TimeSignature,
    pub grouping: BeatGroupingTemplate,
}

impl MeterSpec {
    pub fn new(
        signature: TimeSignature,
        grouping: BeatGroupingTemplate,
    ) -> Result<Self, MeterGridError> {
        let sum: u16 = grouping.groups().iter().map(|&v| u16::from(v)).sum();
        if sum != u16::from(signature.numerator) {
            return Err(MeterGridError::BeatGroupingSumMismatch {
                expected: signature.numerator,
                actual: sum,
            });
        }
        Ok(Self {
            signature,
            grouping,
        })
    }

    pub fn with_default_grouping(signature: TimeSignature) -> Self {
        let grouping = signature.default_grouping();
        Self {
            signature,
            grouping,
        }
    }

    pub fn with_preset(
        signature: TimeSignature,
        preset: BeatGroupingPreset,
    ) -> Result<Self, MeterGridError> {
        let grouping = BeatGroupingTemplate::from_preset(preset, signature)?;
        Ok(Self {
            signature,
            grouping,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BarBeatTick {
    pub bar: u64,
    pub beat: u8,
    pub tick: u64,
}

impl BarBeatTick {
    pub fn new(bar: u64, beat: u8, tick: u64) -> Result<Self, MeterGridError> {
        if bar == 0 {
            return Err(MeterGridError::InvalidBarIndex { bar });
        }
        if beat == 0 {
            return Err(MeterGridError::InvalidBeatIndex {
                beat,
                max_beats: MAX_NUMERATOR,
            });
        }
        Ok(Self { bar, beat, tick })
    }

    pub fn format_display(self) -> String {
        format!("{}:{}:{}", self.bar, self.beat, self.tick)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeterChangeEvent {
    pub start_bar: u64,
    pub start_tick: u64,
    pub spec: MeterSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MasterMeterTimeline {
    ppqn: u32,
    events: Vec<MeterChangeEvent>,
}

impl MasterMeterTimeline {
    pub fn new(ppqn: u32, initial_spec: MeterSpec) -> Result<Self, MeterGridError> {
        let _ = initial_spec.signature.bar_ticks(ppqn)?;
        let initial_event = MeterChangeEvent {
            start_bar: 1,
            start_tick: 0,
            spec: initial_spec,
        };
        Ok(Self {
            ppqn,
            events: vec![initial_event],
        })
    }

    pub fn from_bar_changes(
        ppqn: u32,
        initial_spec: MeterSpec,
        changes: Vec<(u64, MeterSpec)>,
    ) -> Result<Self, MeterGridError> {
        let mut timeline = Self::new(ppqn, initial_spec)?;
        for (start_bar, spec) in changes {
            let _ = timeline.append_meter_change_at_bar(start_bar, spec)?;
        }
        Ok(timeline)
    }

    pub fn ppqn(&self) -> u32 {
        self.ppqn
    }

    pub fn events(&self) -> &[MeterChangeEvent] {
        &self.events
    }

    pub fn append_meter_change_at_bar(
        &mut self,
        start_bar: u64,
        spec: MeterSpec,
    ) -> Result<MeterChangeEvent, MeterGridError> {
        if start_bar == 0 {
            return Err(MeterGridError::InvalidBarIndex { bar: start_bar });
        }
        let _ = spec.signature.bar_ticks(self.ppqn)?;
        let last = match self.events.last() {
            Some(event) => event,
            None => return Err(MeterGridError::InvalidBarIndex { bar: start_bar }),
        };
        if start_bar == last.start_bar {
            return Err(MeterGridError::DuplicateOrOverlappingMeterChange { bar: start_bar });
        }
        if start_bar < last.start_bar {
            return Err(MeterGridError::OutOfOrderMeterChange {
                requested_bar: start_bar,
                last_bar: last.start_bar,
            });
        }
        let bars_elapsed = start_bar - last.start_bar;
        let last_bar_ticks = last.spec.signature.bar_ticks(self.ppqn)?;
        let delta_ticks = bars_elapsed
            .checked_mul(last_bar_ticks)
            .ok_or(MeterGridError::ArithmeticOverflow)?;
        let start_tick = last
            .start_tick
            .checked_add(delta_ticks)
            .ok_or(MeterGridError::ArithmeticOverflow)?;
        let event = MeterChangeEvent {
            start_bar,
            start_tick,
            spec,
        };
        self.events.push(event.clone());
        Ok(event)
    }

    pub fn append_meter_change_at_tick(
        &mut self,
        start_tick: u64,
        spec: MeterSpec,
    ) -> Result<MeterChangeEvent, MeterGridError> {
        let _ = spec.signature.bar_ticks(self.ppqn)?;
        let last = match self.events.last() {
            Some(event) => event,
            None => return Err(MeterGridError::InvalidBarIndex { bar: 0 }),
        };
        if start_tick == last.start_tick {
            return Err(MeterGridError::DuplicateOrOverlappingMeterChange {
                bar: last.start_bar,
            });
        }
        if start_tick < last.start_tick {
            return Err(MeterGridError::OutOfOrderMeterChangeTick {
                requested_tick: start_tick,
                last_tick: last.start_tick,
            });
        }
        let last_bar_ticks = last.spec.signature.bar_ticks(self.ppqn)?;
        let delta = start_tick - last.start_tick;
        if delta % last_bar_ticks != 0 {
            let expected_bar_start = last
                .start_tick
                .checked_add(
                    (delta / last_bar_ticks)
                        .checked_mul(last_bar_ticks)
                        .ok_or(MeterGridError::ArithmeticOverflow)?,
                )
                .ok_or(MeterGridError::ArithmeticOverflow)?;
            return Err(MeterGridError::UnalignedMeterChangeTick {
                tick: start_tick,
                expected_bar_start,
            });
        }
        let bars_elapsed = delta / last_bar_ticks;
        let start_bar = last
            .start_bar
            .checked_add(bars_elapsed)
            .ok_or(MeterGridError::ArithmeticOverflow)?;
        let event = MeterChangeEvent {
            start_bar,
            start_tick,
            spec,
        };
        self.events.push(event.clone());
        Ok(event)
    }

    pub fn active_event_at_tick(&self, tick: u64) -> &MeterChangeEvent {
        let idx = self
            .events
            .partition_point(|event| event.start_tick <= tick);
        let target = idx.saturating_sub(1);
        &self.events[target]
    }

    pub fn active_event_at_bar(&self, bar: u64) -> Result<&MeterChangeEvent, MeterGridError> {
        if bar == 0 {
            return Err(MeterGridError::InvalidBarIndex { bar });
        }
        let idx = self.events.partition_point(|event| event.start_bar <= bar);
        let target = idx.saturating_sub(1);
        Ok(&self.events[target])
    }

    pub fn tick_to_bar_beat_tick(&self, tick: u64) -> Result<BarBeatTick, MeterGridError> {
        let event = self.active_event_at_tick(tick);
        let rel_ticks = tick - event.start_tick;
        let beat_ticks = event.spec.signature.beat_ticks(self.ppqn)?;
        let bar_ticks = event.spec.signature.bar_ticks(self.ppqn)?;
        let bars_offset = rel_ticks / bar_ticks;
        let rem_in_bar = rel_ticks % bar_ticks;
        let beat_zero_based = (rem_in_bar / beat_ticks) as u8;
        let tick_in_beat = rem_in_bar % beat_ticks;
        let bar = event
            .start_bar
            .checked_add(bars_offset)
            .ok_or(MeterGridError::ArithmeticOverflow)?;
        Ok(BarBeatTick {
            bar,
            beat: beat_zero_based + 1,
            tick: tick_in_beat,
        })
    }

    pub fn bar_beat_tick_to_tick(&self, position: BarBeatTick) -> Result<u64, MeterGridError> {
        let event = self.active_event_at_bar(position.bar)?;
        let max_beats = event.spec.signature.numerator;
        if position.beat == 0 || position.beat > max_beats {
            return Err(MeterGridError::InvalidBeatIndex {
                beat: position.beat,
                max_beats,
            });
        }
        let beat_ticks = event.spec.signature.beat_ticks(self.ppqn)?;
        if position.tick >= beat_ticks {
            return Err(MeterGridError::TickWithinBeatOutOfRange {
                tick: position.tick,
                beat_ticks,
            });
        }
        let bar_ticks = event.spec.signature.bar_ticks(self.ppqn)?;
        let bars_offset = position.bar - event.start_bar;
        let bar_tick_offset = bars_offset
            .checked_mul(bar_ticks)
            .ok_or(MeterGridError::ArithmeticOverflow)?;
        let beat_tick_offset = u64::from(position.beat - 1)
            .checked_mul(beat_ticks)
            .ok_or(MeterGridError::ArithmeticOverflow)?;
        event
            .start_tick
            .checked_add(bar_tick_offset)
            .and_then(|v| v.checked_add(beat_tick_offset))
            .and_then(|v| v.checked_add(position.tick))
            .ok_or(MeterGridError::ArithmeticOverflow)
    }

    pub fn accent_at_tick(&self, tick: u64) -> Result<BeatAccentWeight, MeterGridError> {
        let event = self.active_event_at_tick(tick);
        let pos = self.tick_to_bar_beat_tick(tick)?;
        if pos.tick != 0 {
            return Ok(BeatAccentWeight::Subdivision);
        }
        event.spec.grouping.accent_for_beat(pos.beat)
    }

    pub fn bar_range_ticks(&self, bar: u64) -> Result<(u64, u64), MeterGridError> {
        let start = self.bar_beat_tick_to_tick(BarBeatTick {
            bar,
            beat: 1,
            tick: 0,
        })?;
        let event = self.active_event_at_bar(bar)?;
        let bar_ticks = event.spec.signature.bar_ticks(self.ppqn)?;
        let end = start
            .checked_add(bar_ticks)
            .ok_or(MeterGridError::ArithmeticOverflow)?;
        Ok((start, end))
    }

    fn is_meter_change_tick(&self, tick: u64) -> bool {
        self.events
            .binary_search_by_key(&tick, |event| event.start_tick)
            .is_ok()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackMeterMode {
    FollowMaster,
    Polymeter {
        spec: MeterSpec,
        phase_offset_ticks: u64,
    },
    Polyrhythm {
        pulses_per_cycle: u8,
        cycle_ticks: u64,
        phase_offset_ticks: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymeterTrack {
    pub track_id: String,
    pub mode: TrackMeterMode,
}

impl PolymeterTrack {
    pub fn follow_master(track_id: impl Into<String>) -> Result<Self, MeterGridError> {
        let id = track_id.into();
        if id.trim().is_empty() {
            return Err(MeterGridError::EmptyTrackId);
        }
        Ok(Self {
            track_id: id,
            mode: TrackMeterMode::FollowMaster,
        })
    }

    pub fn polymeter(
        track_id: impl Into<String>,
        spec: MeterSpec,
        phase_offset_ticks: u64,
        ppqn: u32,
    ) -> Result<Self, MeterGridError> {
        let id = track_id.into();
        if id.trim().is_empty() {
            return Err(MeterGridError::EmptyTrackId);
        }
        let bar_ticks = spec.signature.bar_ticks(ppqn)?;
        if phase_offset_ticks >= bar_ticks {
            return Err(MeterGridError::InvalidPhaseOffset {
                phase_offset_ticks,
                cycle_ticks: bar_ticks,
            });
        }
        Ok(Self {
            track_id: id,
            mode: TrackMeterMode::Polymeter {
                spec,
                phase_offset_ticks,
            },
        })
    }

    pub fn polyrhythm(
        track_id: impl Into<String>,
        pulses_per_cycle: u8,
        cycle_ticks: u64,
        phase_offset_ticks: u64,
    ) -> Result<Self, MeterGridError> {
        let id = track_id.into();
        if id.trim().is_empty() {
            return Err(MeterGridError::EmptyTrackId);
        }
        if !(MIN_NUMERATOR..=MAX_NUMERATOR).contains(&pulses_per_cycle)
            || cycle_ticks == 0
            || cycle_ticks % u64::from(pulses_per_cycle) != 0
        {
            return Err(MeterGridError::InvalidPolyrhythmConfig);
        }
        if phase_offset_ticks >= cycle_ticks {
            return Err(MeterGridError::InvalidPhaseOffset {
                phase_offset_ticks,
                cycle_ticks,
            });
        }
        Ok(Self {
            track_id: id,
            mode: TrackMeterMode::Polyrhythm {
                pulses_per_cycle,
                cycle_ticks,
                phase_offset_ticks,
            },
        })
    }

    pub fn cycle_ticks(&self, master_bar_ticks: u64, ppqn: u32) -> Result<u64, MeterGridError> {
        match &self.mode {
            TrackMeterMode::FollowMaster => Ok(master_bar_ticks),
            TrackMeterMode::Polymeter { spec, .. } => spec.signature.bar_ticks(ppqn),
            TrackMeterMode::Polyrhythm { cycle_ticks, .. } => Ok(*cycle_ticks),
        }
    }

    pub fn phase_offset_ticks(&self) -> u64 {
        match &self.mode {
            TrackMeterMode::FollowMaster => 0,
            TrackMeterMode::Polymeter {
                phase_offset_ticks, ..
            } => *phase_offset_ticks,
            TrackMeterMode::Polyrhythm {
                phase_offset_ticks, ..
            } => *phase_offset_ticks,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleAlignmentReport {
    pub anchor_tick: u64,
    pub master_bar_ticks: u64,
    pub cycle_ticks: u64,
    pub master_bars_per_cycle: u64,
    pub track_cycles_per_alignment: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridLine {
    pub tick: u64,
    pub position: BarBeatTick,
    pub signature: TimeSignature,
    pub accent: BeatAccentWeight,
    pub is_meter_change: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackGridLine {
    pub tick: u64,
    pub position: BarBeatTick,
    pub accent: BeatAccentWeight,
    pub is_cycle_start: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarGridSnapshot {
    pub ppqn: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub subdivision_divisor: u8,
    pub master_lines: Vec<GridLine>,
    pub track_lines: BTreeMap<String, Vec<TrackGridLine>>,
    pub alignment_ticks: Vec<u64>,
    pub downbeat_count: usize,
    pub alignment_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolymeterBarGridEngine {
    master: MasterMeterTimeline,
    tracks: BTreeMap<String, PolymeterTrack>,
}

impl PolymeterBarGridEngine {
    pub fn new(master: MasterMeterTimeline) -> Self {
        Self {
            master,
            tracks: BTreeMap::new(),
        }
    }

    pub fn master(&self) -> &MasterMeterTimeline {
        &self.master
    }

    pub fn tracks(&self) -> &BTreeMap<String, PolymeterTrack> {
        &self.tracks
    }

    pub fn register_track(&mut self, track: PolymeterTrack) -> Result<(), MeterGridError> {
        if track.track_id.trim().is_empty() {
            return Err(MeterGridError::EmptyTrackId);
        }
        if self.tracks.contains_key(&track.track_id) {
            return Err(MeterGridError::DuplicateTrackId {
                track_id: track.track_id,
            });
        }
        if let TrackMeterMode::Polymeter {
            spec,
            phase_offset_ticks,
        } = &track.mode
        {
            let bar_ticks = spec.signature.bar_ticks(self.master.ppqn())?;
            if *phase_offset_ticks >= bar_ticks {
                return Err(MeterGridError::InvalidPhaseOffset {
                    phase_offset_ticks: *phase_offset_ticks,
                    cycle_ticks: bar_ticks,
                });
            }
        }
        self.tracks.insert(track.track_id.clone(), track);
        Ok(())
    }

    fn get_track(&self, track_id: &str) -> Result<&PolymeterTrack, MeterGridError> {
        self.tracks
            .get(track_id)
            .ok_or_else(|| MeterGridError::TrackNotFound {
                track_id: track_id.to_string(),
            })
    }

    pub fn track_tick_to_bar_beat_tick(
        &self,
        track_id: &str,
        tick: u64,
    ) -> Result<BarBeatTick, MeterGridError> {
        let track = self.get_track(track_id)?;
        match &track.mode {
            TrackMeterMode::FollowMaster => self.master.tick_to_bar_beat_tick(tick),
            TrackMeterMode::Polymeter {
                spec,
                phase_offset_ticks,
            } => {
                if tick < *phase_offset_ticks {
                    return Err(MeterGridError::TickBeforePhaseOffset {
                        tick,
                        phase_offset_ticks: *phase_offset_ticks,
                    });
                }
                let rel = tick - *phase_offset_ticks;
                let beat_ticks = spec.signature.beat_ticks(self.master.ppqn())?;
                let bar_ticks = spec.signature.bar_ticks(self.master.ppqn())?;
                let bar = (rel / bar_ticks)
                    .checked_add(1)
                    .ok_or(MeterGridError::ArithmeticOverflow)?;
                let rem_in_bar = rel % bar_ticks;
                let beat = (rem_in_bar / beat_ticks) as u8 + 1;
                let tick_in_beat = rem_in_bar % beat_ticks;
                Ok(BarBeatTick {
                    bar,
                    beat,
                    tick: tick_in_beat,
                })
            }
            TrackMeterMode::Polyrhythm {
                pulses_per_cycle,
                cycle_ticks,
                phase_offset_ticks,
            } => {
                if tick < *phase_offset_ticks {
                    return Err(MeterGridError::TickBeforePhaseOffset {
                        tick,
                        phase_offset_ticks: *phase_offset_ticks,
                    });
                }
                let rel = tick - *phase_offset_ticks;
                let pulse_ticks = *cycle_ticks / u64::from(*pulses_per_cycle);
                let bar = (rel / *cycle_ticks)
                    .checked_add(1)
                    .ok_or(MeterGridError::ArithmeticOverflow)?;
                let rem_in_cycle = rel % *cycle_ticks;
                let beat = (rem_in_cycle / pulse_ticks) as u8 + 1;
                let tick_in_beat = rem_in_cycle % pulse_ticks;
                Ok(BarBeatTick {
                    bar,
                    beat,
                    tick: tick_in_beat,
                })
            }
        }
    }

    pub fn track_bar_beat_tick_to_tick(
        &self,
        track_id: &str,
        position: BarBeatTick,
    ) -> Result<u64, MeterGridError> {
        let track = self.get_track(track_id)?;
        match &track.mode {
            TrackMeterMode::FollowMaster => self.master.bar_beat_tick_to_tick(position),
            TrackMeterMode::Polymeter {
                spec,
                phase_offset_ticks,
            } => {
                if position.bar == 0 {
                    return Err(MeterGridError::InvalidBarIndex { bar: position.bar });
                }
                let max_beats = spec.signature.numerator;
                if position.beat == 0 || position.beat > max_beats {
                    return Err(MeterGridError::InvalidBeatIndex {
                        beat: position.beat,
                        max_beats,
                    });
                }
                let beat_ticks = spec.signature.beat_ticks(self.master.ppqn())?;
                if position.tick >= beat_ticks {
                    return Err(MeterGridError::TickWithinBeatOutOfRange {
                        tick: position.tick,
                        beat_ticks,
                    });
                }
                let bar_ticks = spec.signature.bar_ticks(self.master.ppqn())?;
                let bar_offset = (position.bar - 1)
                    .checked_mul(bar_ticks)
                    .ok_or(MeterGridError::ArithmeticOverflow)?;
                let beat_offset = u64::from(position.beat - 1)
                    .checked_mul(beat_ticks)
                    .ok_or(MeterGridError::ArithmeticOverflow)?;
                phase_offset_ticks
                    .checked_add(bar_offset)
                    .and_then(|v| v.checked_add(beat_offset))
                    .and_then(|v| v.checked_add(position.tick))
                    .ok_or(MeterGridError::ArithmeticOverflow)
            }
            TrackMeterMode::Polyrhythm {
                pulses_per_cycle,
                cycle_ticks,
                phase_offset_ticks,
            } => {
                if position.bar == 0 {
                    return Err(MeterGridError::InvalidBarIndex { bar: position.bar });
                }
                if position.beat == 0 || position.beat > *pulses_per_cycle {
                    return Err(MeterGridError::InvalidBeatIndex {
                        beat: position.beat,
                        max_beats: *pulses_per_cycle,
                    });
                }
                let pulse_ticks = *cycle_ticks / u64::from(*pulses_per_cycle);
                if position.tick >= pulse_ticks {
                    return Err(MeterGridError::TickWithinBeatOutOfRange {
                        tick: position.tick,
                        beat_ticks: pulse_ticks,
                    });
                }
                let cycle_offset = (position.bar - 1)
                    .checked_mul(*cycle_ticks)
                    .ok_or(MeterGridError::ArithmeticOverflow)?;
                let pulse_offset = u64::from(position.beat - 1)
                    .checked_mul(pulse_ticks)
                    .ok_or(MeterGridError::ArithmeticOverflow)?;
                phase_offset_ticks
                    .checked_add(cycle_offset)
                    .and_then(|v| v.checked_add(pulse_offset))
                    .and_then(|v| v.checked_add(position.tick))
                    .ok_or(MeterGridError::ArithmeticOverflow)
            }
        }
    }

    pub fn track_accent_at_tick(
        &self,
        track_id: &str,
        tick: u64,
    ) -> Result<BeatAccentWeight, MeterGridError> {
        let track = self.get_track(track_id)?;
        match &track.mode {
            TrackMeterMode::FollowMaster => self.master.accent_at_tick(tick),
            TrackMeterMode::Polymeter { spec, .. } => {
                let pos = self.track_tick_to_bar_beat_tick(track_id, tick)?;
                if pos.tick != 0 {
                    return Ok(BeatAccentWeight::Subdivision);
                }
                spec.grouping.accent_for_beat(pos.beat)
            }
            TrackMeterMode::Polyrhythm { .. } => {
                let pos = self.track_tick_to_bar_beat_tick(track_id, tick)?;
                if pos.tick != 0 {
                    Ok(BeatAccentWeight::Subdivision)
                } else if pos.beat == 1 {
                    Ok(BeatAccentWeight::PrimaryDownbeat)
                } else {
                    Ok(BeatAccentWeight::WeakBeat)
                }
            }
        }
    }

    pub fn compute_cycle_alignment(
        &self,
        anchor_tick: u64,
        track_ids: &[&str],
    ) -> Result<CycleAlignmentReport, MeterGridError> {
        let event = self.master.active_event_at_tick(anchor_tick);
        let master_bar_ticks = event.spec.signature.bar_ticks(self.master.ppqn())?;
        let mut cycle_ticks = master_bar_ticks;
        let mut resolved_tracks: Vec<(&str, u64)> = Vec::with_capacity(track_ids.len());
        for &track_id in track_ids {
            let track = self.get_track(track_id)?;
            let track_cycle = track.cycle_ticks(master_bar_ticks, self.master.ppqn())?;
            cycle_ticks = checked_lcm_u64(cycle_ticks, track_cycle)?;
            resolved_tracks.push((track_id, track_cycle));
        }
        let mut track_cycles_per_alignment = BTreeMap::new();
        for (track_id, track_cycle) in resolved_tracks {
            track_cycles_per_alignment.insert(track_id.to_string(), cycle_ticks / track_cycle);
        }
        Ok(CycleAlignmentReport {
            anchor_tick,
            master_bar_ticks,
            cycle_ticks,
            master_bars_per_cycle: cycle_ticks / master_bar_ticks,
            track_cycles_per_alignment,
        })
    }

    pub fn next_alignment_tick(
        &self,
        from_tick: u64,
        track_ids: &[&str],
    ) -> Result<u64, MeterGridError> {
        let event = self.master.active_event_at_tick(from_tick);
        let master_bar_ticks = event.spec.signature.bar_ticks(self.master.ppqn())?;
        let mut remainder = event.start_tick % master_bar_ticks;
        let mut modulus = master_bar_ticks;
        let mut min_valid_tick = from_tick;

        for &track_id in track_ids {
            let track = self.get_track(track_id)?;
            let track_period = track.cycle_ticks(master_bar_ticks, self.master.ppqn())?;
            let track_phase = match &track.mode {
                TrackMeterMode::FollowMaster => event.start_tick % master_bar_ticks,
                TrackMeterMode::Polymeter {
                    phase_offset_ticks, ..
                }
                | TrackMeterMode::Polyrhythm {
                    phase_offset_ticks, ..
                } => {
                    if *phase_offset_ticks > min_valid_tick {
                        min_valid_tick = *phase_offset_ticks;
                    }
                    *phase_offset_ticks % track_period
                }
            };
            let (merged_r, merged_m) =
                merge_congruences(remainder, modulus, track_phase, track_period)?;
            remainder = merged_r;
            modulus = merged_m;
        }

        if min_valid_tick <= remainder {
            return Ok(remainder);
        }
        let delta = min_valid_tick - remainder;
        let steps = (delta + modulus - 1) / modulus;
        let offset = steps
            .checked_mul(modulus)
            .ok_or(MeterGridError::ArithmeticOverflow)?;
        remainder
            .checked_add(offset)
            .ok_or(MeterGridError::ArithmeticOverflow)
    }

    pub fn build_grid_snapshot(
        &self,
        start_tick: u64,
        end_tick: u64,
        subdivision_divisor: u8,
    ) -> Result<BarGridSnapshot, MeterGridError> {
        if start_tick > end_tick {
            return Err(MeterGridError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        if subdivision_divisor == 0 || subdivision_divisor > MAX_SUBDIVISION_DIVISOR {
            return Err(MeterGridError::InvalidSubdivisionDivisor {
                divisor: subdivision_divisor,
            });
        }

        let master_lines = self.collect_master_lines(start_tick, end_tick, subdivision_divisor)?;
        let downbeat_count = master_lines
            .iter()
            .filter(|line| line.accent == BeatAccentWeight::PrimaryDownbeat)
            .count();

        let mut track_lines = BTreeMap::new();
        for (track_id, track) in &self.tracks {
            let lines = self.collect_track_lines(
                track_id,
                track,
                start_tick,
                end_tick,
                subdivision_divisor,
            )?;
            track_lines.insert(track_id.clone(), lines);
        }

        let mut alignment_ticks = Vec::new();
        for line in &master_lines {
            if line.position.beat != 1 || line.position.tick != 0 {
                continue;
            }
            let mut all_aligned = true;
            for track_id in self.tracks.keys() {
                match self.track_tick_to_bar_beat_tick(track_id, line.tick) {
                    Ok(pos) if pos.beat == 1 && pos.tick == 0 => {}
                    _ => {
                        all_aligned = false;
                        break;
                    }
                }
            }
            if all_aligned {
                alignment_ticks.push(line.tick);
            }
        }
        let alignment_count = alignment_ticks.len();

        Ok(BarGridSnapshot {
            ppqn: self.master.ppqn(),
            start_tick,
            end_tick,
            subdivision_divisor,
            master_lines,
            track_lines,
            alignment_ticks,
            downbeat_count,
            alignment_count,
        })
    }

    fn collect_master_lines(
        &self,
        start_tick: u64,
        end_tick: u64,
        subdivision_divisor: u8,
    ) -> Result<Vec<GridLine>, MeterGridError> {
        let mut lines = Vec::new();
        let events = self.master.events();
        for (idx, event) in events.iter().enumerate() {
            let seg_start = event.start_tick;
            let seg_end_exclusive = match events.get(idx + 1) {
                Some(next) => next.start_tick,
                None => u64::MAX,
            };
            if seg_end_exclusive <= start_tick || seg_start > end_tick {
                continue;
            }
            let beat_ticks = event.spec.signature.beat_ticks(self.master.ppqn())?;
            if beat_ticks % u64::from(subdivision_divisor) != 0 {
                return Err(MeterGridError::IndivisibleSubdivisionStep {
                    beat_ticks,
                    divisor: subdivision_divisor,
                });
            }
            let step = beat_ticks / u64::from(subdivision_divisor);
            let window_start = start_tick.max(seg_start);
            let window_end = if seg_end_exclusive == u64::MAX {
                end_tick
            } else {
                end_tick.min(seg_end_exclusive.saturating_sub(1))
            };
            let rel_first = window_start - seg_start;
            let first_step_idx = (rel_first + step - 1) / step;
            let mut cursor = seg_start
                .checked_add(
                    first_step_idx
                        .checked_mul(step)
                        .ok_or(MeterGridError::ArithmeticOverflow)?,
                )
                .ok_or(MeterGridError::ArithmeticOverflow)?;
            while cursor <= window_end {
                let position = self.master.tick_to_bar_beat_tick(cursor)?;
                let accent = self.master.accent_at_tick(cursor)?;
                let is_meter_change = self.master.is_meter_change_tick(cursor);
                lines.push(GridLine {
                    tick: cursor,
                    position,
                    signature: event.spec.signature,
                    accent,
                    is_meter_change,
                });
                match cursor.checked_add(step) {
                    Some(next) => cursor = next,
                    None => break,
                }
            }
        }
        Ok(lines)
    }

    fn collect_track_lines(
        &self,
        track_id: &str,
        track: &PolymeterTrack,
        start_tick: u64,
        end_tick: u64,
        subdivision_divisor: u8,
    ) -> Result<Vec<TrackGridLine>, MeterGridError> {
        match &track.mode {
            TrackMeterMode::FollowMaster => {
                let master_lines =
                    self.collect_master_lines(start_tick, end_tick, subdivision_divisor)?;
                Ok(master_lines
                    .into_iter()
                    .map(|line| TrackGridLine {
                        tick: line.tick,
                        position: line.position,
                        accent: line.accent,
                        is_cycle_start: line.position.beat == 1 && line.position.tick == 0,
                    })
                    .collect())
            }
            TrackMeterMode::Polymeter {
                spec,
                phase_offset_ticks,
            } => {
                let beat_ticks = spec.signature.beat_ticks(self.master.ppqn())?;
                if beat_ticks % u64::from(subdivision_divisor) != 0 {
                    return Err(MeterGridError::IndivisibleSubdivisionStep {
                        beat_ticks,
                        divisor: subdivision_divisor,
                    });
                }
                let step = beat_ticks / u64::from(subdivision_divisor);
                self.collect_periodic_track_lines(
                    track_id,
                    *phase_offset_ticks,
                    step,
                    start_tick,
                    end_tick,
                )
            }
            TrackMeterMode::Polyrhythm {
                pulses_per_cycle,
                cycle_ticks,
                phase_offset_ticks,
            } => {
                let pulse_ticks = *cycle_ticks / u64::from(*pulses_per_cycle);
                if pulse_ticks % u64::from(subdivision_divisor) != 0 {
                    return Err(MeterGridError::IndivisibleSubdivisionStep {
                        beat_ticks: pulse_ticks,
                        divisor: subdivision_divisor,
                    });
                }
                let step = pulse_ticks / u64::from(subdivision_divisor);
                self.collect_periodic_track_lines(
                    track_id,
                    *phase_offset_ticks,
                    step,
                    start_tick,
                    end_tick,
                )
            }
        }
    }

    fn collect_periodic_track_lines(
        &self,
        track_id: &str,
        phase_offset_ticks: u64,
        step: u64,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<Vec<TrackGridLine>, MeterGridError> {
        let mut lines = Vec::new();
        if end_tick < phase_offset_ticks {
            return Ok(lines);
        }
        let window_start = start_tick.max(phase_offset_ticks);
        let rel_first = window_start - phase_offset_ticks;
        let first_step_idx = (rel_first + step - 1) / step;
        let mut cursor = phase_offset_ticks
            .checked_add(
                first_step_idx
                    .checked_mul(step)
                    .ok_or(MeterGridError::ArithmeticOverflow)?,
            )
            .ok_or(MeterGridError::ArithmeticOverflow)?;
        while cursor <= end_tick {
            let position = self.track_tick_to_bar_beat_tick(track_id, cursor)?;
            let accent = self.track_accent_at_tick(track_id, cursor)?;
            lines.push(TrackGridLine {
                tick: cursor,
                position,
                accent,
                is_cycle_start: position.beat == 1 && position.tick == 0,
            });
            match cursor.checked_add(step) {
                Some(next) => cursor = next,
                None => break,
            }
        }
        Ok(lines)
    }
}

pub fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a
}

pub fn checked_lcm_u64(a: u64, b: u64) -> Result<u64, MeterGridError> {
    if a == 0 || b == 0 {
        return Ok(0);
    }
    let g = gcd_u64(a, b);
    (a / g)
        .checked_mul(b)
        .ok_or(MeterGridError::ArithmeticOverflow)
}

fn extended_gcd_i128(a: i128, b: i128) -> (i128, i128, i128) {
    if b == 0 {
        (a, 1, 0)
    } else {
        let (g, x1, y1) = extended_gcd_i128(b, a % b);
        (g, y1, x1 - (a / b) * y1)
    }
}

fn merge_congruences(r1: u64, m1: u64, r2: u64, m2: u64) -> Result<(u64, u64), MeterGridError> {
    let m1_i = i128::from(m1);
    let m2_i = i128::from(m2);
    let r1_i = i128::from(r1 % m1);
    let r2_i = i128::from(r2 % m2);
    let (g, x, _) = extended_gcd_i128(m1_i, m2_i);
    let diff = r2_i - r1_i;
    if diff % g != 0 {
        return Err(MeterGridError::AlignmentUnreachable);
    }
    let lcm = checked_lcm_u64(m1, m2)?;
    let lcm_i = i128::from(lcm);
    let m2_div_g = m2_i / g;
    let factor = ((diff / g) % m2_div_g + m2_div_g) % m2_div_g;
    let x_mod = ((x % m2_div_g) + m2_div_g) % m2_div_g;
    let k = (factor * x_mod) % m2_div_g;
    let merged = (r1_i + m1_i * k) % lcm_i;
    let merged_u64 = u64::try_from(merged).map_err(|_| MeterGridError::ArithmeticOverflow)?;
    Ok((merged_u64, lcm))
}
