use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CountInMode {
    Disabled,
    Bars(u32),
    Beats(u32),
}

impl CountInMode {
    pub fn is_enabled(self) -> bool {
        !matches!(self, Self::Disabled)
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Disabled => "关闭",
            Self::Bars(_) => "按小节",
            Self::Beats(_) => "按拍数",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopAlignmentPolicy {
    StrictBarBoundary,
    BeatBoundary,
    FreeTick,
}

impl LoopAlignmentPolicy {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::StrictBarBoundary => "严格小节线对齐",
            Self::BeatBoundary => "拍线对齐",
            Self::FreeTick => "自由刻度",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignatureSpec {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignatureSpec {
    pub fn ticks_per_beat(self, ticks_per_quarter: u32) -> Result<u64, LoopRegionCountInError> {
        if ticks_per_quarter == 0 {
            return Err(LoopRegionCountInError::InvalidTicksPerQuarter {
                value: ticks_per_quarter,
            });
        }
        validate_time_signature(self)?;
        let numerator_factor = u64::from(ticks_per_quarter).checked_mul(4).ok_or_else(|| {
            LoopRegionCountInError::ArithmeticOverflow {
                context: String::from("计算每拍刻度时发生溢出"),
            }
        })?;
        let denom = u64::from(self.denominator);
        if !numerator_factor.is_multiple_of(denom) {
            return Err(LoopRegionCountInError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(numerator_factor / denom)
    }

    pub fn ticks_per_bar(self, ticks_per_quarter: u32) -> Result<u64, LoopRegionCountInError> {
        let beat_ticks = self.ticks_per_beat(ticks_per_quarter)?;
        beat_ticks
            .checked_mul(u64::from(self.numerator))
            .ok_or_else(|| LoopRegionCountInError::ArithmeticOverflow {
                context: String::from("计算每小节刻度时发生溢出"),
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountInBoundsConfig {
    pub min_bars: u32,
    pub max_bars: u32,
    pub default_bars: u32,
    pub allow_zero_bars: bool,
    pub min_beats: u32,
    pub max_beats: u32,
}

impl Default for CountInBoundsConfig {
    fn default() -> Self {
        Self {
            min_bars: 1,
            max_bars: 16,
            default_bars: 1,
            allow_zero_bars: true,
            min_beats: 1,
            max_beats: 64,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopRegionCountInConfig {
    pub ticks_per_quarter: u32,
    pub time_signature: TimeSignatureSpec,
    pub timeline_end_tick: u64,
    pub alignment_policy: LoopAlignmentPolicy,
    pub min_loop_bars: u32,
    pub max_loop_bars: u32,
    pub count_in_bounds: CountInBoundsConfig,
    pub auto_snap_to_policy: bool,
}

impl Default for LoopRegionCountInConfig {
    fn default() -> Self {
        default_loop_count_in_config()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopRegionInput {
    pub region_id: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub enabled: bool,
    pub punch_in_tick: Option<u64>,
    pub punch_out_tick: Option<u64>,
    pub max_takes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopRegionSpec {
    pub region_id: String,
    pub start_tick: u64,
    pub end_tick: u64,
    pub aligned_start_tick: u64,
    pub aligned_end_tick: u64,
    pub length_ticks: u64,
    pub length_bars: u64,
    pub length_beats: u64,
    pub was_snapped: bool,
    pub punch_in_tick: Option<u64>,
    pub punch_out_tick: Option<u64>,
    pub enabled: bool,
    pub max_takes: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountInSpec {
    pub mode: CountInMode,
    pub total_ticks: u64,
    pub effective_bars: u32,
    pub effective_beats: u32,
    pub pre_roll_start_tick: u64,
    pub clamped_to_timeline_start: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopRegionCountInReport {
    pub loop_spec: LoopRegionSpec,
    pub count_in_spec: CountInSpec,
    pub warnings: Vec<String>,
    pub metadata: BTreeMap<String, String>,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopRegionCountInError {
    EmptyRegionId,
    InvalidTicksPerQuarter {
        value: u32,
    },
    InvalidTimeSignature {
        numerator: u16,
        denominator: u16,
    },
    InvalidBoundsConfig {
        reason: String,
    },
    InvalidLoopRange {
        start_tick: u64,
        end_tick: u64,
    },
    LoopExceedsTimeline {
        end_tick: u64,
        timeline_end_tick: u64,
    },
    LoopStartUnaligned {
        start_tick: u64,
        grid_ticks: u64,
    },
    LoopEndUnaligned {
        end_tick: u64,
        grid_ticks: u64,
    },
    LoopTooShort {
        length_ticks: u64,
        min_ticks: u64,
    },
    LoopTooLong {
        length_ticks: u64,
        max_ticks: u64,
    },
    InvalidPunchRange {
        punch_in_tick: Option<u64>,
        punch_out_tick: Option<u64>,
    },
    PunchOutOfLoopBounds {
        tick: u64,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidMaxTakes {
        max_takes: u32,
    },
    CountInBarsOutOfRange {
        bars: u32,
        min_bars: u32,
        max_bars: u32,
    },
    CountInBeatsOutOfRange {
        beats: u32,
        min_beats: u32,
        max_beats: u32,
    },
    CountInZeroDisallowed,
    DuplicateRegionId {
        region_id: String,
    },
    EmptyBatch,
    ArithmeticOverflow {
        context: String,
    },
}

impl fmt::Display for LoopRegionCountInError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyRegionId => write!(f, "循环区域标识不能为空"),
            Self::InvalidTicksPerQuarter { value } => {
                write!(f, "每四分音符刻度数无效：{value}，必须大于 0")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号无效：{numerator}/{denominator}，分子须在 1 到 32 之间且分母须为 1 到 32 的 2 的幂"
            ),
            Self::InvalidBoundsConfig { reason } => write!(f, "边界配置无效：{reason}"),
            Self::InvalidLoopRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "循环区间无效：起点刻度 {start_tick} 必须小于终点刻度 {end_tick}"
            ),
            Self::LoopExceedsTimeline {
                end_tick,
                timeline_end_tick,
            } => write!(
                f,
                "循环终点刻度 {end_tick} 超出时间线总长度 {timeline_end_tick}"
            ),
            Self::LoopStartUnaligned {
                start_tick,
                grid_ticks,
            } => write!(f, "循环起点刻度 {start_tick} 未对齐到网格步长 {grid_ticks}"),
            Self::LoopEndUnaligned {
                end_tick,
                grid_ticks,
            } => write!(f, "循环终点刻度 {end_tick} 未对齐到网格步长 {grid_ticks}"),
            Self::LoopTooShort {
                length_ticks,
                min_ticks,
            } => write!(f, "循环长度 {length_ticks} 小于最小允许刻度 {min_ticks}"),
            Self::LoopTooLong {
                length_ticks,
                max_ticks,
            } => write!(f, "循环长度 {length_ticks} 超过最大允许刻度 {max_ticks}"),
            Self::InvalidPunchRange {
                punch_in_tick,
                punch_out_tick,
            } => write!(
                f,
                "插录区间无效：起点 {punch_in_tick:?} 与终点 {punch_out_tick:?} 不合法"
            ),
            Self::PunchOutOfLoopBounds {
                tick,
                start_tick,
                end_tick,
            } => write!(f, "插录刻度 {tick} 超出循环区间 [{start_tick}, {end_tick}]"),
            Self::InvalidMaxTakes { max_takes } => {
                write!(f, "最大录制轨次无效：{max_takes}，必须在 1 到 128 之间")
            }
            Self::CountInBarsOutOfRange {
                bars,
                min_bars,
                max_bars,
            } => write!(
                f,
                "预备拍小节数 {bars} 超出允许范围 [{min_bars}, {max_bars}]"
            ),
            Self::CountInBeatsOutOfRange {
                beats,
                min_beats,
                max_beats,
            } => write!(
                f,
                "预备拍拍数 {beats} 超出允许范围 [{min_beats}, {max_beats}]"
            ),
            Self::CountInZeroDisallowed => write!(f, "当前配置不允许将预备拍设置为 0"),
            Self::DuplicateRegionId { region_id } => {
                write!(f, "批次中存在重复的循环区域标识：{region_id}")
            }
            Self::EmptyBatch => write!(f, "循环区域校验批次不能为空"),
            Self::ArithmeticOverflow { context } => write!(f, "算术溢出：{context}"),
        }
    }
}

impl Error for LoopRegionCountInError {}

pub fn default_loop_count_in_config() -> LoopRegionCountInConfig {
    LoopRegionCountInConfig {
        ticks_per_quarter: 960,
        time_signature: TimeSignatureSpec {
            numerator: 4,
            denominator: 4,
        },
        timeline_end_tick: 960 * 4 * 512,
        alignment_policy: LoopAlignmentPolicy::StrictBarBoundary,
        min_loop_bars: 1,
        max_loop_bars: 256,
        count_in_bounds: CountInBoundsConfig::default(),
        auto_snap_to_policy: false,
    }
}

pub fn validate_time_signature(spec: TimeSignatureSpec) -> Result<(), LoopRegionCountInError> {
    let valid_numerator = (1..=32).contains(&spec.numerator);
    let valid_denominator =
        (1..=32).contains(&spec.denominator) && spec.denominator.is_power_of_two();
    if !valid_numerator || !valid_denominator {
        return Err(LoopRegionCountInError::InvalidTimeSignature {
            numerator: spec.numerator,
            denominator: spec.denominator,
        });
    }
    Ok(())
}

pub fn validate_count_in_bounds(
    bounds: &CountInBoundsConfig,
) -> Result<(), LoopRegionCountInError> {
    if bounds.min_bars > bounds.max_bars {
        return Err(LoopRegionCountInError::InvalidBoundsConfig {
            reason: String::from("预备拍最小小节数不能大于最大小节数"),
        });
    }
    if bounds.max_bars == 0 && !bounds.allow_zero_bars {
        return Err(LoopRegionCountInError::InvalidBoundsConfig {
            reason: String::from("禁止 0 小节预备拍时最大小节数必须大于 0"),
        });
    }
    if bounds.default_bars < bounds.min_bars || bounds.default_bars > bounds.max_bars {
        return Err(LoopRegionCountInError::InvalidBoundsConfig {
            reason: String::from("默认预备拍小节数必须位于最小和最大小节数之间"),
        });
    }
    if bounds.min_beats > bounds.max_beats {
        return Err(LoopRegionCountInError::InvalidBoundsConfig {
            reason: String::from("预备拍最小拍数不能大于最大拍数"),
        });
    }
    if bounds.min_beats == 0 {
        return Err(LoopRegionCountInError::InvalidBoundsConfig {
            reason: String::from("预备拍最小拍数必须大于 0"),
        });
    }
    Ok(())
}

pub fn validate_config(config: &LoopRegionCountInConfig) -> Result<(), LoopRegionCountInError> {
    if config.ticks_per_quarter == 0 {
        return Err(LoopRegionCountInError::InvalidTicksPerQuarter {
            value: config.ticks_per_quarter,
        });
    }
    validate_time_signature(config.time_signature)?;
    validate_count_in_bounds(&config.count_in_bounds)?;
    let _ = config
        .time_signature
        .ticks_per_bar(config.ticks_per_quarter)?;
    if config.timeline_end_tick == 0 {
        return Err(LoopRegionCountInError::InvalidBoundsConfig {
            reason: String::from("时间线总刻度长度必须大于 0"),
        });
    }
    if config.min_loop_bars == 0 || config.min_loop_bars > config.max_loop_bars {
        return Err(LoopRegionCountInError::InvalidBoundsConfig {
            reason: String::from("循环最小小节数须大于 0 且不能超过最大小节数"),
        });
    }
    Ok(())
}

pub fn align_tick_to_grid(
    tick: u64,
    grid_ticks: u64,
    round_up: bool,
) -> Result<u64, LoopRegionCountInError> {
    if grid_ticks == 0 {
        return Err(LoopRegionCountInError::InvalidBoundsConfig {
            reason: String::from("对齐网格刻度步长必须大于 0"),
        });
    }
    let remainder = tick % grid_ticks;
    if remainder == 0 {
        return Ok(tick);
    }
    if round_up {
        tick.checked_add(grid_ticks - remainder).ok_or_else(|| {
            LoopRegionCountInError::ArithmeticOverflow {
                context: String::from("向上对齐刻度时发生溢出"),
            }
        })
    } else {
        Ok(tick - remainder)
    }
}

pub fn clamp_count_in_bars(
    bars: u32,
    bounds: &CountInBoundsConfig,
) -> Result<u32, LoopRegionCountInError> {
    validate_count_in_bounds(bounds)?;
    if bars == 0 && bounds.allow_zero_bars {
        return Ok(0);
    }
    if bars == 0 {
        return Ok(bounds.min_bars);
    }
    Ok(bars.clamp(bounds.min_bars, bounds.max_bars))
}

fn alignment_grid_ticks(config: &LoopRegionCountInConfig) -> Result<u64, LoopRegionCountInError> {
    match config.alignment_policy {
        LoopAlignmentPolicy::StrictBarBoundary => config
            .time_signature
            .ticks_per_bar(config.ticks_per_quarter),
        LoopAlignmentPolicy::BeatBoundary => config
            .time_signature
            .ticks_per_beat(config.ticks_per_quarter),
        LoopAlignmentPolicy::FreeTick => Ok(1),
    }
}

pub fn evaluate_count_in_spec(
    mode: CountInMode,
    loop_start_tick: u64,
    config: &LoopRegionCountInConfig,
) -> Result<CountInSpec, LoopRegionCountInError> {
    validate_config(config)?;
    let bar_ticks = config
        .time_signature
        .ticks_per_bar(config.ticks_per_quarter)?;
    let beat_ticks = config
        .time_signature
        .ticks_per_beat(config.ticks_per_quarter)?;
    let beats_per_bar = u32::from(config.time_signature.numerator);

    let (total_ticks, effective_bars, effective_beats) = match mode {
        CountInMode::Disabled => (0, 0, 0),
        CountInMode::Bars(bars) => {
            if bars == 0 {
                if !config.count_in_bounds.allow_zero_bars {
                    return Err(LoopRegionCountInError::CountInZeroDisallowed);
                }
                (0, 0, 0)
            } else {
                if bars < config.count_in_bounds.min_bars || bars > config.count_in_bounds.max_bars
                {
                    return Err(LoopRegionCountInError::CountInBarsOutOfRange {
                        bars,
                        min_bars: config.count_in_bounds.min_bars,
                        max_bars: config.count_in_bounds.max_bars,
                    });
                }
                let ticks = bar_ticks.checked_mul(u64::from(bars)).ok_or_else(|| {
                    LoopRegionCountInError::ArithmeticOverflow {
                        context: String::from("计算按小节预备拍总刻度时发生溢出"),
                    }
                })?;
                let beats = bars.checked_mul(beats_per_bar).ok_or_else(|| {
                    LoopRegionCountInError::ArithmeticOverflow {
                        context: String::from("计算预备拍总拍数时发生溢出"),
                    }
                })?;
                (ticks, bars, beats)
            }
        }
        CountInMode::Beats(beats) => {
            if beats == 0 {
                if !config.count_in_bounds.allow_zero_bars {
                    return Err(LoopRegionCountInError::CountInZeroDisallowed);
                }
                (0, 0, 0)
            } else {
                if beats < config.count_in_bounds.min_beats
                    || beats > config.count_in_bounds.max_beats
                {
                    return Err(LoopRegionCountInError::CountInBeatsOutOfRange {
                        beats,
                        min_beats: config.count_in_bounds.min_beats,
                        max_beats: config.count_in_bounds.max_beats,
                    });
                }
                let ticks = beat_ticks.checked_mul(u64::from(beats)).ok_or_else(|| {
                    LoopRegionCountInError::ArithmeticOverflow {
                        context: String::from("计算按拍预备拍总刻度时发生溢出"),
                    }
                })?;
                let bars = beats.div_ceil(beats_per_bar);
                (ticks, bars, beats)
            }
        }
    };

    let (pre_roll_start_tick, clamped_to_timeline_start) = if total_ticks > loop_start_tick {
        (0, true)
    } else {
        (loop_start_tick - total_ticks, false)
    };

    Ok(CountInSpec {
        mode,
        total_ticks,
        effective_bars,
        effective_beats,
        pre_roll_start_tick,
        clamped_to_timeline_start,
    })
}

pub fn evaluate_loop_region_spec(
    input: &LoopRegionInput,
    config: &LoopRegionCountInConfig,
) -> Result<LoopRegionSpec, LoopRegionCountInError> {
    validate_config(config)?;
    if input.region_id.trim().is_empty() {
        return Err(LoopRegionCountInError::EmptyRegionId);
    }
    if input.max_takes == 0 || input.max_takes > 128 {
        return Err(LoopRegionCountInError::InvalidMaxTakes {
            max_takes: input.max_takes,
        });
    }
    if input.start_tick >= input.end_tick {
        return Err(LoopRegionCountInError::InvalidLoopRange {
            start_tick: input.start_tick,
            end_tick: input.end_tick,
        });
    }

    let grid_ticks = alignment_grid_ticks(config)?;
    let (aligned_start_tick, aligned_end_tick) = if config.auto_snap_to_policy {
        let s = align_tick_to_grid(input.start_tick, grid_ticks, false)?;
        let e = align_tick_to_grid(input.end_tick, grid_ticks, true)?;
        (s, e)
    } else {
        if !input.start_tick.is_multiple_of(grid_ticks) {
            return Err(LoopRegionCountInError::LoopStartUnaligned {
                start_tick: input.start_tick,
                grid_ticks,
            });
        }
        if !input.end_tick.is_multiple_of(grid_ticks) {
            return Err(LoopRegionCountInError::LoopEndUnaligned {
                end_tick: input.end_tick,
                grid_ticks,
            });
        }
        (input.start_tick, input.end_tick)
    };

    if aligned_start_tick >= aligned_end_tick {
        return Err(LoopRegionCountInError::InvalidLoopRange {
            start_tick: aligned_start_tick,
            end_tick: aligned_end_tick,
        });
    }
    if aligned_end_tick > config.timeline_end_tick {
        return Err(LoopRegionCountInError::LoopExceedsTimeline {
            end_tick: aligned_end_tick,
            timeline_end_tick: config.timeline_end_tick,
        });
    }

    let bar_ticks = config
        .time_signature
        .ticks_per_bar(config.ticks_per_quarter)?;
    let beat_ticks = config
        .time_signature
        .ticks_per_beat(config.ticks_per_quarter)?;
    let length_ticks = aligned_end_tick - aligned_start_tick;
    let min_ticks = bar_ticks
        .checked_mul(u64::from(config.min_loop_bars))
        .ok_or_else(|| LoopRegionCountInError::ArithmeticOverflow {
            context: String::from("计算最小循环刻度时发生溢出"),
        })?;
    let max_ticks = bar_ticks
        .checked_mul(u64::from(config.max_loop_bars))
        .ok_or_else(|| LoopRegionCountInError::ArithmeticOverflow {
            context: String::from("计算最大循环刻度时发生溢出"),
        })?;

    if length_ticks < min_ticks {
        return Err(LoopRegionCountInError::LoopTooShort {
            length_ticks,
            min_ticks,
        });
    }
    if length_ticks > max_ticks {
        return Err(LoopRegionCountInError::LoopTooLong {
            length_ticks,
            max_ticks,
        });
    }

    validate_punch_bounds(
        input.punch_in_tick,
        input.punch_out_tick,
        aligned_start_tick,
        aligned_end_tick,
    )?;

    let was_snapped = aligned_start_tick != input.start_tick || aligned_end_tick != input.end_tick;
    let length_bars = length_ticks.div_ceil(bar_ticks);
    let length_beats = length_ticks.div_ceil(beat_ticks);

    Ok(LoopRegionSpec {
        region_id: input.region_id.clone(),
        start_tick: input.start_tick,
        end_tick: input.end_tick,
        aligned_start_tick,
        aligned_end_tick,
        length_ticks,
        length_bars,
        length_beats,
        was_snapped,
        punch_in_tick: input.punch_in_tick,
        punch_out_tick: input.punch_out_tick,
        enabled: input.enabled,
        max_takes: input.max_takes,
    })
}

fn validate_punch_bounds(
    punch_in_tick: Option<u64>,
    punch_out_tick: Option<u64>,
    start_tick: u64,
    end_tick: u64,
) -> Result<(), LoopRegionCountInError> {
    if let Some(pin) = punch_in_tick
        && (pin < start_tick || pin >= end_tick)
    {
        return Err(LoopRegionCountInError::PunchOutOfLoopBounds {
            tick: pin,
            start_tick,
            end_tick,
        });
    }
    if let Some(pout) = punch_out_tick
        && (pout <= start_tick || pout > end_tick)
    {
        return Err(LoopRegionCountInError::PunchOutOfLoopBounds {
            tick: pout,
            start_tick,
            end_tick,
        });
    }
    if let (Some(pin), Some(pout)) = (punch_in_tick, punch_out_tick)
        && pin >= pout
    {
        return Err(LoopRegionCountInError::InvalidPunchRange {
            punch_in_tick,
            punch_out_tick,
        });
    }
    Ok(())
}

pub fn validate_loop_region_and_count_in(
    input: &LoopRegionInput,
    count_in_mode: CountInMode,
    config: &LoopRegionCountInConfig,
) -> Result<LoopRegionCountInReport, LoopRegionCountInError> {
    let loop_spec = evaluate_loop_region_spec(input, config)?;
    let count_in_spec =
        evaluate_count_in_spec(count_in_mode, loop_spec.aligned_start_tick, config)?;

    let mut warnings = Vec::new();
    let mut tags = BTreeSet::new();
    let mut metadata = BTreeMap::new();

    if loop_spec.was_snapped {
        warnings.push(format!(
            "循环区间已自动吸附至 {} 网格：[{}, {}]",
            config.alignment_policy.display_name_zh(),
            loop_spec.aligned_start_tick,
            loop_spec.aligned_end_tick
        ));
        tags.insert(String::from("auto_snapped"));
    }
    if count_in_spec.clamped_to_timeline_start {
        warnings.push(String::from("预备拍前滚起点已裁剪至时间线起始刻度 0"));
        tags.insert(String::from("pre_roll_clamped"));
    }
    if loop_spec.enabled {
        tags.insert(String::from("enabled"));
    } else {
        tags.insert(String::from("disabled"));
    }
    if count_in_spec.mode.is_enabled() {
        tags.insert(String::from("count_in_active"));
    }
    if loop_spec.punch_in_tick.is_some() || loop_spec.punch_out_tick.is_some() {
        tags.insert(String::from("punch_enabled"));
    }

    metadata.insert(
        String::from("alignment_policy"),
        String::from(config.alignment_policy.display_name_zh()),
    );
    metadata.insert(
        String::from("count_in_mode"),
        String::from(count_in_spec.mode.display_name_zh()),
    );
    metadata.insert(
        String::from("time_signature"),
        format!(
            "{}/{}",
            config.time_signature.numerator, config.time_signature.denominator
        ),
    );
    metadata.insert(
        String::from("length_bars"),
        loop_spec.length_bars.to_string(),
    );

    Ok(LoopRegionCountInReport {
        loop_spec,
        count_in_spec,
        warnings,
        metadata,
        tags,
    })
}

pub fn validate_loop_region_batch(
    items: &[(LoopRegionInput, CountInMode)],
    config: &LoopRegionCountInConfig,
) -> Result<BTreeMap<String, LoopRegionCountInReport>, LoopRegionCountInError> {
    if items.is_empty() {
        return Err(LoopRegionCountInError::EmptyBatch);
    }
    validate_config(config)?;
    let mut reports = BTreeMap::new();
    for (input, mode) in items {
        let report = validate_loop_region_and_count_in(input, *mode, config)?;
        if reports.contains_key(&report.loop_spec.region_id) {
            return Err(LoopRegionCountInError::DuplicateRegionId {
                region_id: report.loop_spec.region_id,
            });
        }
        reports.insert(report.loop_spec.region_id.clone(), report);
    }
    Ok(reports)
}

pub fn has_overlapping_loop_regions(specs: &[LoopRegionSpec]) -> bool {
    if specs.len() < 2 {
        return false;
    }
    let mut intervals: Vec<(u64, u64)> = specs
        .iter()
        .filter(|s| s.enabled)
        .map(|s| (s.aligned_start_tick, s.aligned_end_tick))
        .collect();
    intervals.sort_unstable();
    for pair in intervals.windows(2) {
        if pair[1].0 < pair[0].1 {
            return true;
        }
    }
    false
}

pub fn collect_enabled_region_ids(
    reports: &BTreeMap<String, LoopRegionCountInReport>,
) -> BTreeSet<String> {
    reports
        .iter()
        .filter(|(_, report)| report.loop_spec.enabled)
        .map(|(id, _)| id.clone())
        .collect()
}

#[cfg(test)]
mod tests;
