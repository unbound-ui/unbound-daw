use std::collections::BTreeMap;
use std::fmt;

const MAX_TIME_SIGNATURE_VALUE: u16 = 64;
const MAX_PRE_ROLL_BARS: u16 = 32;
const MAX_TOTAL_PRE_ORIGIN_TICKS: u64 = 10_000_000;
const MIN_SUPPORTED_BAR: i32 = -1024;
const MAX_SUPPORTED_BAR: i32 = 100_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnacrusisError {
    InvalidPpq(u32),
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidPickupDuration {
        pickup_ticks: u64,
        full_bar_ticks: u64,
    },
    NegativeOriginOutOfRange(i64),
    MeterChangeBeforeMeasureOne(i32),
    DuplicateMeterChange(i32),
    InvalidBarNumberZero,
    BarOutOfRange(i32),
    BeatOutOfRange {
        bar: i32,
        beat: u16,
        min_beat: u16,
        max_beat: u16,
    },
    SubTickOutOfRange {
        tick: u32,
        ticks_per_beat: u64,
    },
    TickArithmeticOverflow,
    PickupExceedsPreRollLimit {
        total_ticks: u64,
        limit_ticks: u64,
    },
    InvalidRulerRange {
        start_bar: i32,
        end_bar: i32,
    },
    NonDivisibleBeatTicks {
        ppq: u32,
        denominator: u16,
    },
    PickupBeatBeforeStart {
        bar: i32,
        beat: u16,
        start_beat: u16,
    },
}

impl fmt::Display for AnacrusisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => write!(f, "每四分音符刻度数无效：{ppq}，必须大于零"),
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号无效：{numerator}/{denominator}，分子须在 1 至 64 之间且分母须为 1 至 64 的二的幂"
            ),
            Self::InvalidPickupDuration {
                pickup_ticks,
                full_bar_ticks,
            } => write!(
                f,
                "弱起小节长度无效：{pickup_ticks} 刻度，必须大于零且严格小于首小节完整长度 {full_bar_ticks} 刻度"
            ),
            Self::NegativeOriginOutOfRange(tick) => {
                write!(f, "弱起或预备拍负向偏移超出可表示范围：{tick}")
            }
            Self::MeterChangeBeforeMeasureOne(bar) => {
                write!(f, "拍号变更不得早于第 1 小节强拍基准，当前小节：{bar}")
            }
            Self::DuplicateMeterChange(bar) => {
                write!(f, "第 {bar} 小节已存在重复的拍号变更记录")
            }
            Self::InvalidBarNumberZero => {
                write!(f, "跳过零小节编号模式下禁止使用第 0 小节")
            }
            Self::BarOutOfRange(bar) => {
                write!(f, "小节编号超出允许范围：{bar}")
            }
            Self::BeatOutOfRange {
                bar,
                beat,
                min_beat,
                max_beat,
            } => write!(
                f,
                "第 {bar} 小节拍号 {beat} 越界，有效范围为 {min_beat} 至 {max_beat}"
            ),
            Self::SubTickOutOfRange {
                tick,
                ticks_per_beat,
            } => write!(
                f,
                "拍内子刻度 {tick} 越界，单拍长度仅 {ticks_per_beat} 刻度"
            ),
            Self::TickArithmeticOverflow => {
                write!(f, "时间线刻度坐标计算发生算术溢出")
            }
            Self::PickupExceedsPreRollLimit {
                total_ticks,
                limit_ticks,
            } => write!(
                f,
                "弱起与预备拍总长度 {total_ticks} 刻度超出上限 {limit_ticks} 刻度"
            ),
            Self::InvalidRulerRange { start_bar, end_bar } => {
                write!(
                    f,
                    "标尺区间无效：起始小节 {start_bar} 大于结束小节 {end_bar}"
                )
            }
            Self::NonDivisibleBeatTicks { ppq, denominator } => {
                write!(
                    f,
                    "每四分音符 {ppq} 刻度无法按分母 {denominator} 整除单拍刻度"
                )
            }
            Self::PickupBeatBeforeStart {
                bar,
                beat,
                start_beat,
            } => write!(
                f,
                "弱起小节 {bar} 中的第 {beat} 拍早于实际弱起起点第 {start_beat} 拍"
            ),
        }
    }
}

impl std::error::Error for AnacrusisError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum BarNumberingConvention {
    #[default]
    SkipZeroNegativeBars,
    IncludeZeroBar,
}

impl BarNumberingConvention {
    pub fn pickup_bar_number(self) -> i32 {
        match self {
            Self::SkipZeroNegativeBars => -1,
            Self::IncludeZeroBar => 0,
        }
    }

    pub fn is_valid_bar(self, bar: i32) -> Result<(), AnacrusisError> {
        if !(MIN_SUPPORTED_BAR..=MAX_SUPPORTED_BAR).contains(&bar) {
            return Err(AnacrusisError::BarOutOfRange(bar));
        }
        if self == Self::SkipZeroNegativeBars && bar == 0 {
            return Err(AnacrusisError::InvalidBarNumberZero);
        }
        Ok(())
    }

    pub fn bar_label_zh(self, bar: i32, is_anacrusis: bool, is_pre_roll: bool) -> String {
        if is_anacrusis {
            format!("弱起 {bar}")
        } else if is_pre_roll {
            format!("预备 {bar}")
        } else {
            format!("第 {bar} 小节")
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum PickupAlignmentMode {
    #[default]
    OriginAtPickupStart,
    RightAlignedToDownbeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, AnacrusisError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(&self) -> Result<(), AnacrusisError> {
        let valid_num = (1..=MAX_TIME_SIGNATURE_VALUE).contains(&self.numerator);
        let valid_den = (1..=MAX_TIME_SIGNATURE_VALUE).contains(&self.denominator)
            && self.denominator.is_power_of_two();
        if !valid_num || !valid_den {
            return Err(AnacrusisError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn ticks_per_beat(&self, ppq: u32) -> Result<u64, AnacrusisError> {
        if ppq == 0 {
            return Err(AnacrusisError::InvalidPpq(ppq));
        }
        self.validate()?;
        let whole_note_ticks = (ppq as u64)
            .checked_mul(4)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        let den = self.denominator as u64;
        if whole_note_ticks % den != 0 {
            return Err(AnacrusisError::NonDivisibleBeatTicks {
                ppq,
                denominator: self.denominator,
            });
        }
        Ok(whole_note_ticks / den)
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> Result<u64, AnacrusisError> {
        let beat_ticks = self.ticks_per_beat(ppq)?;
        beat_ticks
            .checked_mul(self.numerator as u64)
            .ok_or(AnacrusisError::TickArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeterChangePoint {
    pub bar_number: i32,
    pub signature: TimeSignature,
}

impl MeterChangePoint {
    pub fn new(bar_number: i32, signature: TimeSignature) -> Result<Self, AnacrusisError> {
        if bar_number < 1 {
            return Err(AnacrusisError::MeterChangeBeforeMeasureOne(bar_number));
        }
        signature.validate()?;
        Ok(Self {
            bar_number,
            signature,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PickupBarConfig {
    pub ppq: u32,
    pub initial_signature: TimeSignature,
    pub pickup_numerator: u16,
    pub pickup_denominator: u16,
    pub pre_roll_bars: u16,
    pub numbering: BarNumberingConvention,
    pub alignment: PickupAlignmentMode,
}

impl PickupBarConfig {
    pub fn validate(&self) -> Result<(), AnacrusisError> {
        if self.ppq == 0 {
            return Err(AnacrusisError::InvalidPpq(self.ppq));
        }
        self.initial_signature.validate()?;
        let pickup_sig = TimeSignature::new(self.pickup_numerator, self.pickup_denominator)?;
        let pickup_ticks = pickup_sig.ticks_per_bar(self.ppq)?;
        let full_bar_ticks = self.initial_signature.ticks_per_bar(self.ppq)?;
        if pickup_ticks == 0 || pickup_ticks >= full_bar_ticks {
            return Err(AnacrusisError::InvalidPickupDuration {
                pickup_ticks,
                full_bar_ticks,
            });
        }
        if self.pre_roll_bars > MAX_PRE_ROLL_BARS {
            let total_ticks = full_bar_ticks
                .checked_mul(self.pre_roll_bars as u64)
                .and_then(|v| v.checked_add(pickup_ticks))
                .ok_or(AnacrusisError::TickArithmeticOverflow)?;
            return Err(AnacrusisError::PickupExceedsPreRollLimit {
                total_ticks,
                limit_ticks: MAX_TOTAL_PRE_ORIGIN_TICKS,
            });
        }
        let pre_roll_ticks = full_bar_ticks
            .checked_mul(self.pre_roll_bars as u64)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        let total_ticks = pre_roll_ticks
            .checked_add(pickup_ticks)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        if total_ticks > MAX_TOTAL_PRE_ORIGIN_TICKS {
            return Err(AnacrusisError::PickupExceedsPreRollLimit {
                total_ticks,
                limit_ticks: MAX_TOTAL_PRE_ORIGIN_TICKS,
            });
        }
        let _ = i64::try_from(total_ticks)
            .map_err(|_| AnacrusisError::NegativeOriginOutOfRange(i64::MIN))?;
        Ok(())
    }

    pub fn pickup_ticks(&self) -> Result<u64, AnacrusisError> {
        let pickup_sig = TimeSignature::new(self.pickup_numerator, self.pickup_denominator)?;
        pickup_sig.ticks_per_bar(self.ppq)
    }

    pub fn pre_roll_ticks(&self) -> Result<u64, AnacrusisError> {
        let full_bar_ticks = self.initial_signature.ticks_per_bar(self.ppq)?;
        full_bar_ticks
            .checked_mul(self.pre_roll_bars as u64)
            .ok_or(AnacrusisError::TickArithmeticOverflow)
    }

    pub fn pickup_leading_ticks(&self) -> Result<u64, AnacrusisError> {
        let full_bar_ticks = self.initial_signature.ticks_per_bar(self.ppq)?;
        let pickup_ticks = self.pickup_ticks()?;
        full_bar_ticks
            .checked_sub(pickup_ticks)
            .ok_or(AnacrusisError::InvalidPickupDuration {
                pickup_ticks,
                full_bar_ticks,
            })
    }

    pub fn pickup_start_beat(&self) -> Result<u16, AnacrusisError> {
        let leading = self.pickup_leading_ticks()?;
        let beat_ticks = self.initial_signature.ticks_per_beat(self.ppq)?;
        let whole_beats_skipped = leading / beat_ticks;
        let start_beat = whole_beats_skipped
            .checked_add(1)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        u16::try_from(start_beat).map_err(|_| AnacrusisError::TickArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MusicalBarBeatTick {
    pub bar: i32,
    pub beat: u16,
    pub tick: u32,
    pub is_anacrusis: bool,
    pub is_pre_roll: bool,
}

impl MusicalBarBeatTick {
    pub fn format_label(&self) -> String {
        format!("{}.{}.{:03}", self.bar, self.beat, self.tick)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RulerTickMark {
    pub timeline_tick: i64,
    pub bar: i32,
    pub beat: u16,
    pub is_bar_line: bool,
    pub is_downbeat_origin: bool,
    pub is_anacrusis: bool,
    pub is_pre_roll: bool,
    pub label_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BarOffsetSummary {
    pub pickup_ticks: u64,
    pub pre_roll_ticks: u64,
    pub downbeat_origin_tick: i64,
    pub pickup_start_tick: i64,
    pub pre_roll_start_tick: i64,
    pub pickup_start_beat: u16,
    pub meter_change_count: usize,
    pub numbering: BarNumberingConvention,
    pub alignment: PickupAlignmentMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnacrusisCoordinateMapper {
    config: PickupBarConfig,
    meter_changes: BTreeMap<i32, TimeSignature>,
}

impl AnacrusisCoordinateMapper {
    pub fn new(config: PickupBarConfig) -> Result<Self, AnacrusisError> {
        config.validate()?;
        let mut meter_changes = BTreeMap::new();
        meter_changes.insert(1, config.initial_signature);
        Ok(Self {
            config,
            meter_changes,
        })
    }

    pub fn config(&self) -> &PickupBarConfig {
        &self.config
    }

    pub fn add_meter_change(&mut self, point: MeterChangePoint) -> Result<(), AnacrusisError> {
        if point.bar_number < 1 {
            return Err(AnacrusisError::MeterChangeBeforeMeasureOne(
                point.bar_number,
            ));
        }
        if point.bar_number > MAX_SUPPORTED_BAR {
            return Err(AnacrusisError::BarOutOfRange(point.bar_number));
        }
        let _ = point.signature.ticks_per_bar(self.config.ppq)?;
        if self.meter_changes.contains_key(&point.bar_number) {
            return Err(AnacrusisError::DuplicateMeterChange(point.bar_number));
        }
        self.meter_changes.insert(point.bar_number, point.signature);
        Ok(())
    }

    pub fn signature_at_bar(&self, bar: i32) -> Result<TimeSignature, AnacrusisError> {
        self.config.numbering.is_valid_bar(bar)?;
        if bar < 1 {
            return Ok(self.config.initial_signature);
        }
        let mut found = self.config.initial_signature;
        for (&change_bar, &sig) in &self.meter_changes {
            if change_bar <= bar {
                found = sig;
            } else {
                break;
            }
        }
        Ok(found)
    }

    pub fn downbeat_tick(&self) -> Result<i64, AnacrusisError> {
        match self.config.alignment {
            PickupAlignmentMode::OriginAtPickupStart => {
                let pickup = self.config.pickup_ticks()?;
                i64::try_from(pickup).map_err(|_| AnacrusisError::TickArithmeticOverflow)
            }
            PickupAlignmentMode::RightAlignedToDownbeat => Ok(0),
        }
    }

    pub fn pickup_start_tick(&self) -> Result<i64, AnacrusisError> {
        let downbeat = self.downbeat_tick()?;
        let pickup = self.config.pickup_ticks()?;
        let pickup_i64 =
            i64::try_from(pickup).map_err(|_| AnacrusisError::TickArithmeticOverflow)?;
        downbeat
            .checked_sub(pickup_i64)
            .ok_or(AnacrusisError::TickArithmeticOverflow)
    }

    pub fn pre_roll_start_tick(&self) -> Result<i64, AnacrusisError> {
        let pickup_start = self.pickup_start_tick()?;
        let pre_roll = self.config.pre_roll_ticks()?;
        let pre_roll_i64 =
            i64::try_from(pre_roll).map_err(|_| AnacrusisError::TickArithmeticOverflow)?;
        pickup_start
            .checked_sub(pre_roll_i64)
            .ok_or(AnacrusisError::TickArithmeticOverflow)
    }

    pub fn bar_duration_ticks(&self, bar: i32) -> Result<u64, AnacrusisError> {
        self.config.numbering.is_valid_bar(bar)?;
        let pickup_bar = self.config.numbering.pickup_bar_number();
        if bar == pickup_bar {
            return self.config.pickup_ticks();
        }
        let sig = self.signature_at_bar(bar)?;
        sig.ticks_per_bar(self.config.ppq)
    }

    pub fn bar_start_tick(&self, bar: i32) -> Result<i64, AnacrusisError> {
        self.config.numbering.is_valid_bar(bar)?;
        let downbeat = self.downbeat_tick()?;
        let pickup_bar = self.config.numbering.pickup_bar_number();
        if bar == 1 {
            return Ok(downbeat);
        }
        if bar == pickup_bar {
            return self.pickup_start_tick();
        }
        if bar > 1 {
            let mut acc = downbeat;
            let mut current = 1;
            while current < bar {
                let sig = self.signature_at_bar(current)?;
                let len = sig.ticks_per_bar(self.config.ppq)?;
                let len_i64 =
                    i64::try_from(len).map_err(|_| AnacrusisError::TickArithmeticOverflow)?;
                acc = acc
                    .checked_add(len_i64)
                    .ok_or(AnacrusisError::TickArithmeticOverflow)?;
                current += 1;
            }
            return Ok(acc);
        }
        let distance_bars = (pickup_bar as i64)
            .checked_sub(bar as i64)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        let full_bar_ticks = self
            .config
            .initial_signature
            .ticks_per_bar(self.config.ppq)?;
        let full_bar_i64 =
            i64::try_from(full_bar_ticks).map_err(|_| AnacrusisError::TickArithmeticOverflow)?;
        let offset = distance_bars
            .checked_mul(full_bar_i64)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        let pickup_start = self.pickup_start_tick()?;
        pickup_start
            .checked_sub(offset)
            .ok_or(AnacrusisError::TickArithmeticOverflow)
    }

    pub fn shift_bar_index(&self, bar: i32, delta_bars: i32) -> Result<i32, AnacrusisError> {
        self.config.numbering.is_valid_bar(bar)?;
        let ord = self.bar_to_ordinal(bar)?;
        let shifted = ord
            .checked_add(delta_bars as i64)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        self.ordinal_to_bar(shifted)
    }

    pub fn musical_to_tick(&self, pos: MusicalBarBeatTick) -> Result<i64, AnacrusisError> {
        self.config.numbering.is_valid_bar(pos.bar)?;
        let pickup_bar = self.config.numbering.pickup_bar_number();
        let sig = self.signature_at_bar(pos.bar)?;
        let beat_ticks = sig.ticks_per_beat(self.config.ppq)?;
        if (pos.tick as u64) >= beat_ticks {
            return Err(AnacrusisError::SubTickOutOfRange {
                tick: pos.tick,
                ticks_per_beat: beat_ticks,
            });
        }
        if pos.beat < 1 || pos.beat > sig.numerator {
            return Err(AnacrusisError::BeatOutOfRange {
                bar: pos.bar,
                beat: pos.beat,
                min_beat: 1,
                max_beat: sig.numerator,
            });
        }
        if pos.bar == pickup_bar {
            let leading = self.config.pickup_leading_ticks()?;
            let full_bar_ticks = sig.ticks_per_bar(self.config.ppq)?;
            let pos_in_full_bar = ((pos.beat - 1) as u64)
                .checked_mul(beat_ticks)
                .and_then(|v| v.checked_add(pos.tick as u64))
                .ok_or(AnacrusisError::TickArithmeticOverflow)?;
            if pos_in_full_bar < leading {
                let start_beat = self.config.pickup_start_beat()?;
                return Err(AnacrusisError::PickupBeatBeforeStart {
                    bar: pos.bar,
                    beat: pos.beat,
                    start_beat,
                });
            }
            let offset_from_downbeat = (pos_in_full_bar as i64)
                .checked_sub(full_bar_ticks as i64)
                .ok_or(AnacrusisError::TickArithmeticOverflow)?;
            let downbeat = self.downbeat_tick()?;
            return downbeat
                .checked_add(offset_from_downbeat)
                .ok_or(AnacrusisError::TickArithmeticOverflow);
        }
        let bar_start = self.bar_start_tick(pos.bar)?;
        let beat_offset = ((pos.beat - 1) as u64)
            .checked_mul(beat_ticks)
            .and_then(|v| v.checked_add(pos.tick as u64))
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        let beat_offset_i64 =
            i64::try_from(beat_offset).map_err(|_| AnacrusisError::TickArithmeticOverflow)?;
        bar_start
            .checked_add(beat_offset_i64)
            .ok_or(AnacrusisError::TickArithmeticOverflow)
    }

    pub fn tick_to_musical(&self, tick: i64) -> Result<MusicalBarBeatTick, AnacrusisError> {
        let downbeat = self.downbeat_tick()?;
        let pickup_bar = self.config.numbering.pickup_bar_number();
        let pickup_start = self.pickup_start_tick()?;
        if tick >= downbeat {
            let mut rem = tick
                .checked_sub(downbeat)
                .ok_or(AnacrusisError::TickArithmeticOverflow)?;
            let mut bar = 1;
            loop {
                if bar > MAX_SUPPORTED_BAR {
                    return Err(AnacrusisError::BarOutOfRange(bar));
                }
                let sig = self.signature_at_bar(bar)?;
                let bar_len = sig.ticks_per_bar(self.config.ppq)? as i64;
                if rem < bar_len {
                    let beat_ticks = sig.ticks_per_beat(self.config.ppq)? as i64;
                    let beat = (rem / beat_ticks) as u16 + 1;
                    let sub_tick = (rem % beat_ticks) as u32;
                    return Ok(MusicalBarBeatTick {
                        bar,
                        beat,
                        tick: sub_tick,
                        is_anacrusis: false,
                        is_pre_roll: false,
                    });
                }
                rem -= bar_len;
                bar += 1;
            }
        }
        if tick >= pickup_start {
            let sig = self.config.initial_signature;
            let full_bar_ticks = sig.ticks_per_bar(self.config.ppq)? as i64;
            let beat_ticks = sig.ticks_per_beat(self.config.ppq)? as i64;
            let rel = tick
                .checked_sub(downbeat)
                .ok_or(AnacrusisError::TickArithmeticOverflow)?;
            let pos_in_full_bar = full_bar_ticks
                .checked_add(rel)
                .ok_or(AnacrusisError::TickArithmeticOverflow)?;
            let beat = (pos_in_full_bar / beat_ticks) as u16 + 1;
            let sub_tick = (pos_in_full_bar % beat_ticks) as u32;
            return Ok(MusicalBarBeatTick {
                bar: pickup_bar,
                beat,
                tick: sub_tick,
                is_anacrusis: true,
                is_pre_roll: false,
            });
        }
        let sig = self.config.initial_signature;
        let full_bar_ticks = sig.ticks_per_bar(self.config.ppq)? as i64;
        let beat_ticks = sig.ticks_per_beat(self.config.ppq)? as i64;
        let delta_before_pickup = pickup_start
            .checked_sub(tick)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        let bars_back = (delta_before_pickup + full_bar_ticks - 1) / full_bar_ticks;
        let bar_i64 = (pickup_bar as i64)
            .checked_sub(bars_back)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        let bar =
            i32::try_from(bar_i64).map_err(|_| AnacrusisError::NegativeOriginOutOfRange(tick))?;
        self.config.numbering.is_valid_bar(bar)?;
        let bar_start = pickup_start
            .checked_sub(bars_back * full_bar_ticks)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        let in_bar = tick
            .checked_sub(bar_start)
            .ok_or(AnacrusisError::TickArithmeticOverflow)?;
        let beat = (in_bar / beat_ticks) as u16 + 1;
        let sub_tick = (in_bar % beat_ticks) as u32;
        Ok(MusicalBarBeatTick {
            bar,
            beat,
            tick: sub_tick,
            is_anacrusis: false,
            is_pre_roll: true,
        })
    }

    pub fn beat_offset_from_downbeat(&self, tick: i64) -> Result<i64, AnacrusisError> {
        let downbeat = self.downbeat_tick()?;
        tick.checked_sub(downbeat)
            .ok_or(AnacrusisError::TickArithmeticOverflow)
    }

    pub fn build_ruler_marks(
        &self,
        start_bar: i32,
        end_bar: i32,
    ) -> Result<Vec<RulerTickMark>, AnacrusisError> {
        self.config.numbering.is_valid_bar(start_bar)?;
        self.config.numbering.is_valid_bar(end_bar)?;
        if start_bar > end_bar {
            return Err(AnacrusisError::InvalidRulerRange { start_bar, end_bar });
        }
        let start_ord = self.bar_to_ordinal(start_bar)?;
        let end_ord = self.bar_to_ordinal(end_bar)?;
        let pickup_bar = self.config.numbering.pickup_bar_number();
        let downbeat = self.downbeat_tick()?;
        let mut marks = Vec::new();
        for ord in start_ord..=end_ord {
            let bar = self.ordinal_to_bar(ord)?;
            let sig = self.signature_at_bar(bar)?;
            let is_anacrusis = bar == pickup_bar;
            let is_pre_roll = bar < pickup_bar;
            let first_beat = if is_anacrusis {
                self.config.pickup_start_beat()?
            } else {
                1
            };
            for beat in first_beat..=sig.numerator {
                let tick = self.musical_to_tick(MusicalBarBeatTick {
                    bar,
                    beat,
                    tick: 0,
                    is_anacrusis,
                    is_pre_roll,
                })?;
                let is_bar_line = beat == first_beat;
                let is_downbeat_origin = tick == downbeat;
                let label_zh = if is_bar_line {
                    self.config
                        .numbering
                        .bar_label_zh(bar, is_anacrusis, is_pre_roll)
                } else {
                    format!("{bar}.{beat}")
                };
                marks.push(RulerTickMark {
                    timeline_tick: tick,
                    bar,
                    beat,
                    is_bar_line,
                    is_downbeat_origin,
                    is_anacrusis,
                    is_pre_roll,
                    label_zh,
                });
            }
        }
        Ok(marks)
    }

    pub fn summary(&self) -> Result<BarOffsetSummary, AnacrusisError> {
        Ok(BarOffsetSummary {
            pickup_ticks: self.config.pickup_ticks()?,
            pre_roll_ticks: self.config.pre_roll_ticks()?,
            downbeat_origin_tick: self.downbeat_tick()?,
            pickup_start_tick: self.pickup_start_tick()?,
            pre_roll_start_tick: self.pre_roll_start_tick()?,
            pickup_start_beat: self.config.pickup_start_beat()?,
            meter_change_count: self.meter_changes.len(),
            numbering: self.config.numbering,
            alignment: self.config.alignment,
        })
    }

    pub fn format_timeline_tick_zh(&self, tick: i64) -> Result<String, AnacrusisError> {
        let pos = self.tick_to_musical(tick)?;
        let prefix = self
            .config
            .numbering
            .bar_label_zh(pos.bar, pos.is_anacrusis, pos.is_pre_roll);
        Ok(format!("{prefix} 第 {} 拍 +{} 刻度", pos.beat, pos.tick))
    }

    fn bar_to_ordinal(&self, bar: i32) -> Result<i64, AnacrusisError> {
        self.config.numbering.is_valid_bar(bar)?;
        match self.config.numbering {
            BarNumberingConvention::IncludeZeroBar => Ok(bar as i64),
            BarNumberingConvention::SkipZeroNegativeBars => {
                if bar >= 1 {
                    Ok((bar - 1) as i64)
                } else {
                    Ok(bar as i64)
                }
            }
        }
    }

    fn ordinal_to_bar(&self, ordinal: i64) -> Result<i32, AnacrusisError> {
        let bar_i64 = match self.config.numbering {
            BarNumberingConvention::IncludeZeroBar => ordinal,
            BarNumberingConvention::SkipZeroNegativeBars => {
                if ordinal >= 0 {
                    ordinal
                        .checked_add(1)
                        .ok_or(AnacrusisError::TickArithmeticOverflow)?
                } else {
                    ordinal
                }
            }
        };
        let bar = i32::try_from(bar_i64).map_err(|_| AnacrusisError::BarOutOfRange(i32::MAX))?;
        self.config.numbering.is_valid_bar(bar)?;
        Ok(bar)
    }
}

#[cfg(test)]
mod tests;
