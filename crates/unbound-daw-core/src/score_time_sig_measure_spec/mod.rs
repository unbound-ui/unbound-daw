use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimeSigMeasureError {
    ZeroPpq,
    InvalidNumerator {
        numerator: u16,
    },
    InvalidDenominator {
        denominator: u16,
    },
    EmptyBeatGrouping,
    ZeroBeatGroup,
    BeatGroupingSumMismatch {
        expected: u16,
        actual: u16,
    },
    ArithmeticOverflow,
    ZeroPickupTicks,
    PickupNotShorterThanMeasure {
        pickup_ticks: u64,
        measure_ticks: u64,
    },
    ZeroTotalMeasures,
    MeasureIndexOutOfRange {
        measure_index: u32,
        total_measures: u32,
    },
    DisplayMeasureNotFound {
        display_measure: u32,
    },
    TickOutOfRange {
        tick: u64,
        total_ticks: u64,
    },
}

impl fmt::Display for TimeSigMeasureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroPpq => write!(f, "每四分音符刻度数必须大于零"),
            Self::InvalidNumerator { numerator } => {
                write!(f, "拍号分子 {numerator} 无效，必须在 1 到 64 之间")
            }
            Self::InvalidDenominator { denominator } => {
                write!(
                    f,
                    "拍号分母 {denominator} 无效，必须为 1 到 64 之间的 2 的幂"
                )
            }
            Self::EmptyBeatGrouping => write!(f, "拍组划分不能为空"),
            Self::ZeroBeatGroup => write!(f, "拍组长度必须大于零"),
            Self::BeatGroupingSumMismatch { expected, actual } => {
                write!(f, "拍组总拍数 {actual} 与拍号分子 {expected} 不一致")
            }
            Self::ArithmeticOverflow => write!(f, "刻度或小节时长计算发生溢出"),
            Self::ZeroPickupTicks => write!(f, "弱起小节时长必须大于零"),
            Self::PickupNotShorterThanMeasure {
                pickup_ticks,
                measure_ticks,
            } => write!(
                f,
                "弱起小节时长 {pickup_ticks} 必须小于首小节完整时长 {measure_ticks}"
            ),
            Self::ZeroTotalMeasures => write!(f, "乐谱总小节数必须大于零"),
            Self::MeasureIndexOutOfRange {
                measure_index,
                total_measures,
            } => write!(
                f,
                "逻辑小节索引 {measure_index} 超出范围（总小节数 {total_measures}）"
            ),
            Self::DisplayMeasureNotFound { display_measure } => {
                write!(f, "未找到显示小节号 {display_measure}")
            }
            Self::TickOutOfRange { tick, total_ticks } => {
                write!(f, "刻度位置 {tick} 超出乐谱总时长 {total_ticks}")
            }
        }
    }
}

impl Error for TimeSigMeasureError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeterKind {
    Simple,
    Compound,
    Irregular,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatAccent {
    Downbeat,
    Secondary,
    Weak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    numerator: u16,
    denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, TimeSigMeasureError> {
        if numerator == 0 || numerator > 64 {
            return Err(TimeSigMeasureError::InvalidNumerator { numerator });
        }
        if denominator == 0 || denominator > 64 || !denominator.is_power_of_two() {
            return Err(TimeSigMeasureError::InvalidDenominator { denominator });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn numerator(self) -> u16 {
        self.numerator
    }

    pub fn denominator(self) -> u16 {
        self.denominator
    }

    pub fn meter_kind(self) -> MeterKind {
        if self.numerator >= 6 && self.numerator.is_multiple_of(3) {
            MeterKind::Compound
        } else if matches!(self.numerator, 1 | 2 | 3 | 4 | 8 | 16)
            || (self.numerator > 4 && self.numerator.is_multiple_of(4))
        {
            MeterKind::Simple
        } else {
            MeterKind::Irregular
        }
    }

    pub fn unit_ticks(self, ppq: u32) -> Result<u64, TimeSigMeasureError> {
        if ppq == 0 {
            return Err(TimeSigMeasureError::ZeroPpq);
        }
        let whole_ticks = u64::from(ppq)
            .checked_mul(4)
            .ok_or(TimeSigMeasureError::ArithmeticOverflow)?;
        Ok(whole_ticks / u64::from(self.denominator))
    }

    pub fn measure_ticks(self, ppq: u32) -> Result<u64, TimeSigMeasureError> {
        if ppq == 0 {
            return Err(TimeSigMeasureError::ZeroPpq);
        }
        let whole_ticks = u64::from(ppq)
            .checked_mul(4)
            .ok_or(TimeSigMeasureError::ArithmeticOverflow)?;
        let scaled = whole_ticks
            .checked_mul(u64::from(self.numerator))
            .ok_or(TimeSigMeasureError::ArithmeticOverflow)?;
        Ok(scaled / u64::from(self.denominator))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BeatGrouping {
    groups: Vec<u16>,
}

impl BeatGrouping {
    pub fn new(sig: TimeSignature, groups: Vec<u16>) -> Result<Self, TimeSigMeasureError> {
        if groups.is_empty() {
            return Err(TimeSigMeasureError::EmptyBeatGrouping);
        }
        let mut sum: u32 = 0;
        for &g in &groups {
            if g == 0 {
                return Err(TimeSigMeasureError::ZeroBeatGroup);
            }
            sum = sum
                .checked_add(u32::from(g))
                .ok_or(TimeSigMeasureError::ArithmeticOverflow)?;
        }
        if sum != u32::from(sig.numerator()) {
            let actual = u16::try_from(sum).unwrap_or(u16::MAX);
            return Err(TimeSigMeasureError::BeatGroupingSumMismatch {
                expected: sig.numerator(),
                actual,
            });
        }
        Ok(Self { groups })
    }

    pub fn default_for(sig: TimeSignature) -> Self {
        let num = sig.numerator();
        let groups = match sig.meter_kind() {
            MeterKind::Compound => vec![3; usize::from(num / 3)],
            MeterKind::Simple => vec![1; usize::from(num)],
            MeterKind::Irregular => split_irregular_groups(num),
        };
        Self { groups }
    }

    pub fn groups(&self) -> &[u16] {
        &self.groups
    }

    pub fn group_boundaries(
        &self,
        sig: TimeSignature,
        ppq: u32,
    ) -> Result<Vec<BeatBoundary>, TimeSigMeasureError> {
        let measure_total = sig.measure_ticks(ppq)?;
        let num = u64::from(sig.numerator());
        let mut out = Vec::with_capacity(self.groups.len());
        let mut beat_cursor: u64 = 0;
        let mut prev_tick: u64 = 0;
        for (idx, &group_len) in self.groups.iter().enumerate() {
            beat_cursor = beat_cursor
                .checked_add(u64::from(group_len))
                .ok_or(TimeSigMeasureError::ArithmeticOverflow)?;
            let next_tick = if idx + 1 == self.groups.len() {
                measure_total
            } else {
                let scaled = measure_total
                    .checked_mul(beat_cursor)
                    .ok_or(TimeSigMeasureError::ArithmeticOverflow)?;
                scaled / num
            };
            let accent = if idx == 0 {
                BeatAccent::Downbeat
            } else {
                BeatAccent::Secondary
            };
            out.push(BeatBoundary {
                group_index: u16::try_from(idx)
                    .map_err(|_| TimeSigMeasureError::ArithmeticOverflow)?,
                start_tick: prev_tick,
                duration_ticks: next_tick.saturating_sub(prev_tick),
                beat_count: group_len,
                accent,
            });
            prev_tick = next_tick;
        }
        Ok(out)
    }

    pub fn sub_beat_accent(&self, sub_beat_in_measure: u16) -> BeatAccent {
        if sub_beat_in_measure == 0 {
            return BeatAccent::Downbeat;
        }
        let mut cursor: u16 = 0;
        for &g in &self.groups {
            if sub_beat_in_measure == cursor {
                return BeatAccent::Secondary;
            }
            cursor = cursor.saturating_add(g);
        }
        BeatAccent::Weak
    }
}

fn split_irregular_groups(numerator: u16) -> Vec<u16> {
    match numerator {
        5 => vec![3, 2],
        7 => vec![2, 2, 3],
        10 => vec![3, 3, 2, 2],
        11 => vec![3, 3, 3, 2],
        13 => vec![3, 3, 3, 2, 2],
        _ => {
            let mut groups = Vec::new();
            let mut rem = numerator;
            while rem > 4 {
                groups.push(3);
                rem -= 3;
            }
            if rem == 4 {
                groups.push(2);
                groups.push(2);
            } else if rem > 0 {
                groups.push(rem);
            }
            groups
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatBoundary {
    pub group_index: u16,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub beat_count: u16,
    pub accent: BeatAccent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSigChange {
    pub measure_index: u32,
    pub signature: TimeSignature,
    pub grouping: BeatGrouping,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSigMap {
    entries: BTreeMap<u32, TimeSigChange>,
}

impl TimeSigMap {
    pub fn new(
        initial: TimeSignature,
        initial_grouping: Option<BeatGrouping>,
    ) -> Result<Self, TimeSigMeasureError> {
        let grouping = match initial_grouping {
            Some(g) => BeatGrouping::new(initial, g.groups)?,
            None => BeatGrouping::default_for(initial),
        };
        let mut entries = BTreeMap::new();
        entries.insert(
            0,
            TimeSigChange {
                measure_index: 0,
                signature: initial,
                grouping,
            },
        );
        Ok(Self { entries })
    }

    pub fn set_change(
        &mut self,
        measure_index: u32,
        signature: TimeSignature,
        grouping: Option<BeatGrouping>,
    ) -> Result<(), TimeSigMeasureError> {
        let validated = match grouping {
            Some(g) => BeatGrouping::new(signature, g.groups)?,
            None => BeatGrouping::default_for(signature),
        };
        self.entries.insert(
            measure_index,
            TimeSigChange {
                measure_index,
                signature,
                grouping: validated,
            },
        );
        Ok(())
    }

    pub fn change_at_measure(&self, measure_index: u32) -> Option<&TimeSigChange> {
        self.entries
            .range(..=measure_index)
            .next_back()
            .map(|(_, v)| v)
    }

    pub fn changes(&self) -> Vec<&TimeSigChange> {
        self.entries.values().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AnacrusisSpec {
    pickup_ticks: u64,
    compensate_final_measure: bool,
}

impl AnacrusisSpec {
    pub fn new(
        pickup_ticks: u64,
        first_sig: TimeSignature,
        ppq: u32,
        compensate_final_measure: bool,
    ) -> Result<Self, TimeSigMeasureError> {
        if pickup_ticks == 0 {
            return Err(TimeSigMeasureError::ZeroPickupTicks);
        }
        let full_ticks = first_sig.measure_ticks(ppq)?;
        if pickup_ticks >= full_ticks {
            return Err(TimeSigMeasureError::PickupNotShorterThanMeasure {
                pickup_ticks,
                measure_ticks: full_ticks,
            });
        }
        Ok(Self {
            pickup_ticks,
            compensate_final_measure,
        })
    }

    pub fn pickup_ticks(self) -> u64 {
        self.pickup_ticks
    }

    pub fn compensate_final_measure(self) -> bool {
        self.compensate_final_measure
    }

    pub fn trailing_measure_ticks(
        self,
        final_sig: TimeSignature,
        ppq: u32,
    ) -> Result<u64, TimeSigMeasureError> {
        let full = final_sig.measure_ticks(ppq)?;
        if self.compensate_final_measure && full > self.pickup_ticks {
            Ok(full - self.pickup_ticks)
        } else {
            Ok(full)
        }
    }

    pub fn is_complementary(
        self,
        actual_final_ticks: u64,
        final_sig: TimeSignature,
        ppq: u32,
    ) -> Result<bool, TimeSigMeasureError> {
        let full = final_sig.measure_ticks(ppq)?;
        let combined = self
            .pickup_ticks
            .checked_add(actual_final_ticks)
            .ok_or(TimeSigMeasureError::ArithmeticOverflow)?;
        Ok(combined == full)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureSpan {
    pub logical_index: u32,
    pub display_number: u32,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub is_anacrusis: bool,
    pub is_compensated_final: bool,
    pub signature: TimeSignature,
    pub grouping: BeatGrouping,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalPosition {
    pub display_measure: u32,
    pub beat_group_index: u16,
    pub sub_beat_index: u16,
    pub tick_in_sub_beat: u64,
    pub accent: BeatAccent,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreMeasurePlan {
    ppq: u32,
    spans: Vec<MeasureSpan>,
    total_ticks: u64,
    anacrusis: Option<AnacrusisSpec>,
}

impl ScoreMeasurePlan {
    pub fn build(
        ppq: u32,
        time_sig_map: &TimeSigMap,
        anacrusis: Option<AnacrusisSpec>,
        total_measures: u32,
    ) -> Result<Self, TimeSigMeasureError> {
        if ppq == 0 {
            return Err(TimeSigMeasureError::ZeroPpq);
        }
        if total_measures == 0 {
            return Err(TimeSigMeasureError::ZeroTotalMeasures);
        }

        let mut spans = Vec::with_capacity(
            usize::try_from(total_measures).map_err(|_| TimeSigMeasureError::ArithmeticOverflow)?,
        );
        let mut cursor_tick: u64 = 0;

        for idx in 0..total_measures {
            let change = time_sig_map.change_at_measure(idx).ok_or(
                TimeSigMeasureError::MeasureIndexOutOfRange {
                    measure_index: idx,
                    total_measures,
                },
            )?;
            let full_ticks = change.signature.measure_ticks(ppq)?;
            let is_anacrusis = idx == 0 && anacrusis.is_some();
            let is_last = idx + 1 == total_measures;
            let mut is_compensated_final = false;

            let duration_ticks = if is_anacrusis {
                let spec = match anacrusis {
                    Some(s) => s,
                    None => return Err(TimeSigMeasureError::ZeroPickupTicks),
                };
                if spec.pickup_ticks() >= full_ticks {
                    return Err(TimeSigMeasureError::PickupNotShorterThanMeasure {
                        pickup_ticks: spec.pickup_ticks(),
                        measure_ticks: full_ticks,
                    });
                }
                spec.pickup_ticks()
            } else if is_last {
                match anacrusis {
                    Some(spec)
                        if spec.compensate_final_measure() && full_ticks > spec.pickup_ticks() =>
                    {
                        is_compensated_final = true;
                        full_ticks - spec.pickup_ticks()
                    }
                    _ => full_ticks,
                }
            } else {
                full_ticks
            };

            let display_number = if anacrusis.is_some() { idx } else { idx + 1 };

            spans.push(MeasureSpan {
                logical_index: idx,
                display_number,
                start_tick: cursor_tick,
                duration_ticks,
                is_anacrusis,
                is_compensated_final,
                signature: change.signature,
                grouping: change.grouping.clone(),
            });

            cursor_tick = cursor_tick
                .checked_add(duration_ticks)
                .ok_or(TimeSigMeasureError::ArithmeticOverflow)?;
        }

        Ok(Self {
            ppq,
            spans,
            total_ticks: cursor_tick,
            anacrusis,
        })
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn total_ticks(&self) -> u64 {
        self.total_ticks
    }

    pub fn spans(&self) -> &[MeasureSpan] {
        &self.spans
    }

    pub fn measure_span(&self, logical_index: u32) -> Result<&MeasureSpan, TimeSigMeasureError> {
        let total_measures =
            u32::try_from(self.spans.len()).map_err(|_| TimeSigMeasureError::ArithmeticOverflow)?;
        let idx = usize::try_from(logical_index).map_err(|_| {
            TimeSigMeasureError::MeasureIndexOutOfRange {
                measure_index: logical_index,
                total_measures,
            }
        })?;
        self.spans
            .get(idx)
            .ok_or(TimeSigMeasureError::MeasureIndexOutOfRange {
                measure_index: logical_index,
                total_measures,
            })
    }

    pub fn display_measure_to_tick(
        &self,
        display_measure: u32,
    ) -> Result<u64, TimeSigMeasureError> {
        self.spans
            .iter()
            .find(|s| s.display_number == display_measure)
            .map(|s| s.start_tick)
            .ok_or(TimeSigMeasureError::DisplayMeasureNotFound { display_measure })
    }

    pub fn barline_ticks(&self) -> Vec<u64> {
        let mut ticks = Vec::with_capacity(self.spans.len() + 1);
        for span in &self.spans {
            ticks.push(span.start_tick);
        }
        ticks.push(self.total_ticks);
        ticks
    }

    pub fn tick_to_position(&self, tick: u64) -> Result<MusicalPosition, TimeSigMeasureError> {
        if tick >= self.total_ticks {
            return Err(TimeSigMeasureError::TickOutOfRange {
                tick,
                total_ticks: self.total_ticks,
            });
        }
        let span = self
            .spans
            .iter()
            .find(|s| {
                let end = s.start_tick.saturating_add(s.duration_ticks);
                tick >= s.start_tick && tick < end
            })
            .ok_or(TimeSigMeasureError::TickOutOfRange {
                tick,
                total_ticks: self.total_ticks,
            })?;

        let rel_tick = tick.saturating_sub(span.start_tick);
        let full_ticks = span.signature.measure_ticks(self.ppq)?;
        let effective_rel = if span.is_anacrusis {
            rel_tick.saturating_add(full_ticks.saturating_sub(span.duration_ticks))
        } else {
            rel_tick
        };

        let unit = span.signature.unit_ticks(self.ppq)?;
        let sub_beat_raw = if unit == 0 { 0 } else { effective_rel / unit };
        let sub_beat_index =
            u16::try_from(sub_beat_raw).map_err(|_| TimeSigMeasureError::ArithmeticOverflow)?;
        let tick_in_sub_beat = if unit == 0 { 0 } else { effective_rel % unit };

        let boundaries = span.grouping.group_boundaries(span.signature, self.ppq)?;
        let beat_group_index = boundaries
            .iter()
            .find(|b| {
                effective_rel >= b.start_tick
                    && effective_rel < b.start_tick.saturating_add(b.duration_ticks)
            })
            .map(|b| b.group_index)
            .unwrap_or(0);
        let accent = span.grouping.sub_beat_accent(sub_beat_index);

        Ok(MusicalPosition {
            display_measure: span.display_number,
            beat_group_index,
            sub_beat_index,
            tick_in_sub_beat,
            accent,
        })
    }

    pub fn check_final_measure_balance(
        &self,
        actual_final_ticks: u64,
    ) -> Result<bool, TimeSigMeasureError> {
        let Some(last_span) = self.spans.last() else {
            return Err(TimeSigMeasureError::ZeroTotalMeasures);
        };
        match self.anacrusis {
            Some(spec) => spec.is_complementary(actual_final_ticks, last_span.signature, self.ppq),
            None => Ok(actual_final_ticks == last_span.signature.measure_ticks(self.ppq)?),
        }
    }
}
