use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NudgeError {
    InvalidConfig(String),
    InvalidStep(String),
    ItemNotFound(String),
    EmptySelection,
    LockedItemBlocked(String),
    OutOfBounds {
        item_id: String,
        target: i128,
        min_bound: i128,
        max_bound: i128,
    },
    SourceBoundsExceeded {
        item_id: String,
        detail: String,
    },
    MinLengthViolated {
        item_id: String,
        length: u64,
        min_length: u64,
    },
    DuplicateItemId(String),
    ArithmeticOverflow(String),
}

impl fmt::Display for NudgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "微移配置无效：{}", msg),
            Self::InvalidStep(msg) => write!(f, "微移步进无效：{}", msg),
            Self::ItemNotFound(id) => write!(f, "未找到目标对象：{}", id),
            Self::EmptySelection => write!(f, "微移选中集合为空"),
            Self::LockedItemBlocked(id) => write!(f, "目标对象已锁定，无法微移：{}", id),
            Self::OutOfBounds {
                item_id,
                target,
                min_bound,
                max_bound,
            } => write!(
                f,
                "对象 {} 微移目标位置 {} 超出时间轴边界 [{}, {}]",
                item_id, target, min_bound, max_bound
            ),
            Self::SourceBoundsExceeded { item_id, detail } => {
                write!(f, "对象 {} 超出源媒体边界：{}", item_id, detail)
            }
            Self::MinLengthViolated {
                item_id,
                length,
                min_length,
            } => write!(
                f,
                "对象 {} 裁剪后长度 {} 小于最小允许长度 {}",
                item_id, length, min_length
            ),
            Self::DuplicateItemId(id) => write!(f, "存在重复的对象标识：{}", id),
            Self::ArithmeticOverflow(msg) => write!(f, "时间轴微移计算溢出：{}", msg),
        }
    }
}

impl Error for NudgeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimecodeFrameRate {
    Fps23976,
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
    Fps50,
    Fps5994,
    Fps60,
}

impl TimecodeFrameRate {
    pub fn ratio(self) -> (u128, u128) {
        match self {
            Self::Fps23976 => (24_000, 1_001),
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps2997Drop | Self::Fps2997NonDrop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps5994 => (60_000, 1_001),
            Self::Fps60 => (60, 1),
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Fps23976 => "23.976 帧/秒",
            Self::Fps24 => "24 帧/秒",
            Self::Fps25 => "25 帧/秒",
            Self::Fps2997Drop => "29.97 丢帧/秒",
            Self::Fps2997NonDrop => "29.97 非丢帧/秒",
            Self::Fps30 => "30 帧/秒",
            Self::Fps50 => "50 帧/秒",
            Self::Fps5994 => "59.94 帧/秒",
            Self::Fps60 => "60 帧/秒",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineNudgeConfig {
    pub sample_rate_hz: u32,
    pub frame_rate: TimecodeFrameRate,
    pub subframes_per_frame: u32,
    pub ppq: u32,
    pub tempo_bpm_milli: u32,
    pub grid_origin_sample: u64,
    pub timeline_min_sample: u64,
    pub timeline_max_sample: u64,
}

impl TimelineNudgeConfig {
    pub fn default_48k_30fps() -> Self {
        Self {
            sample_rate_hz: 48_000,
            frame_rate: TimecodeFrameRate::Fps30,
            subframes_per_frame: 100,
            ppq: 960,
            tempo_bpm_milli: 120_000,
            grid_origin_sample: 0,
            timeline_min_sample: 0,
            timeline_max_sample: 48_000 * 3_600,
        }
    }

    pub fn validate(&self) -> Result<(), NudgeError> {
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(NudgeError::InvalidConfig(
                "采样率必须在 8000 至 384000 赫兹之间".to_string(),
            ));
        }
        if self.subframes_per_frame == 0 || self.subframes_per_frame > 1_000 {
            return Err(NudgeError::InvalidConfig(
                "每帧子帧数必须在 1 至 1000 之间".to_string(),
            ));
        }
        if self.ppq == 0 || self.ppq > 96_000 {
            return Err(NudgeError::InvalidConfig(
                "每四分音符刻度数必须在 1 至 96000 之间".to_string(),
            ));
        }
        if self.tempo_bpm_milli < 1_000 || self.tempo_bpm_milli > 1_000_000 {
            return Err(NudgeError::InvalidConfig(
                "速度必须在 1.000 至 1000.000 拍/分之间".to_string(),
            ));
        }
        if self.timeline_max_sample <= self.timeline_min_sample {
            return Err(NudgeError::InvalidConfig(
                "时间轴上限必须大于时间轴下限".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NudgeDirection {
    Left,
    Right,
}

impl NudgeDirection {
    pub fn sign(self) -> i128 {
        match self {
            Self::Left => -1,
            Self::Right => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NudgeUnit {
    Samples { count: u64 },
    Microseconds { micros: u64 },
    Frames { count: u64 },
    Subframes { count: u64 },
    MusicalTicks { ticks: u64 },
    MusicalNoteValue { numerator: u32, denominator: u32 },
    GridDivision { grid_step_samples: u64 },
}

impl NudgeUnit {
    pub fn milliseconds(millis: u64) -> Result<Self, NudgeError> {
        let micros = millis
            .checked_mul(1_000)
            .ok_or_else(|| NudgeError::ArithmeticOverflow("毫秒转微秒溢出".to_string()))?;
        Ok(Self::Microseconds { micros })
    }

    pub fn exact_ratio(self, config: &TimelineNudgeConfig) -> Result<(u128, u128), NudgeError> {
        config.validate()?;
        let sr = u128::from(config.sample_rate_hz);
        match self {
            Self::Samples { count } => {
                if count == 0 {
                    return Err(NudgeError::InvalidStep("采样点步进必须大于 0".to_string()));
                }
                Ok((u128::from(count), 1))
            }
            Self::Microseconds { micros } => {
                if micros == 0 {
                    return Err(NudgeError::InvalidStep("微秒步进必须大于 0".to_string()));
                }
                let num = u128::from(micros).checked_mul(sr).ok_or_else(|| {
                    NudgeError::ArithmeticOverflow("微秒步进分子溢出".to_string())
                })?;
                Ok((num, 1_000_000))
            }
            Self::Frames { count } => {
                if count == 0 {
                    return Err(NudgeError::InvalidStep("帧步进必须大于 0".to_string()));
                }
                let (fps_num, fps_den) = config.frame_rate.ratio();
                let num = u128::from(count)
                    .checked_mul(sr)
                    .and_then(|v| v.checked_mul(fps_den))
                    .ok_or_else(|| NudgeError::ArithmeticOverflow("帧步进分子溢出".to_string()))?;
                Ok((num, fps_num))
            }
            Self::Subframes { count } => {
                if count == 0 {
                    return Err(NudgeError::InvalidStep("子帧步进必须大于 0".to_string()));
                }
                let (fps_num, fps_den) = config.frame_rate.ratio();
                let num = u128::from(count)
                    .checked_mul(sr)
                    .and_then(|v| v.checked_mul(fps_den))
                    .ok_or_else(|| {
                        NudgeError::ArithmeticOverflow("子帧步进分子溢出".to_string())
                    })?;
                let den = fps_num
                    .checked_mul(u128::from(config.subframes_per_frame))
                    .ok_or_else(|| {
                        NudgeError::ArithmeticOverflow("子帧步进分母溢出".to_string())
                    })?;
                Ok((num, den))
            }
            Self::MusicalTicks { ticks } => {
                if ticks == 0 {
                    return Err(NudgeError::InvalidStep(
                        "节拍刻度步进必须大于 0".to_string(),
                    ));
                }
                let num = u128::from(ticks)
                    .checked_mul(sr)
                    .and_then(|v| v.checked_mul(60_000))
                    .ok_or_else(|| {
                        NudgeError::ArithmeticOverflow("刻度步进分子溢出".to_string())
                    })?;
                let den = u128::from(config.ppq)
                    .checked_mul(u128::from(config.tempo_bpm_milli))
                    .ok_or_else(|| {
                        NudgeError::ArithmeticOverflow("刻度步进分母溢出".to_string())
                    })?;
                Ok((num, den))
            }
            Self::MusicalNoteValue {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(NudgeError::InvalidStep(
                        "音符时值分子与分母必须大于 0".to_string(),
                    ));
                }
                let num = u128::from(numerator)
                    .checked_mul(4)
                    .and_then(|v| v.checked_mul(sr))
                    .and_then(|v| v.checked_mul(60_000))
                    .ok_or_else(|| {
                        NudgeError::ArithmeticOverflow("音符时值分子溢出".to_string())
                    })?;
                let den = u128::from(denominator)
                    .checked_mul(u128::from(config.tempo_bpm_milli))
                    .ok_or_else(|| {
                        NudgeError::ArithmeticOverflow("音符时值分母溢出".to_string())
                    })?;
                Ok((num, den))
            }
            Self::GridDivision { grid_step_samples } => {
                if grid_step_samples == 0 {
                    return Err(NudgeError::InvalidStep(
                        "网格步进采样数必须大于 0".to_string(),
                    ));
                }
                Ok((u128::from(grid_step_samples), 1))
            }
        }
    }

    pub fn resolve_step_samples_rounded(
        self,
        config: &TimelineNudgeConfig,
        multiplier: u32,
    ) -> Result<u64, NudgeError> {
        if multiplier == 0 {
            return Err(NudgeError::InvalidStep(
                "步进倍乘系数必须大于 0".to_string(),
            ));
        }
        let (num, den) = self.exact_ratio(config)?;
        let scaled = num
            .checked_mul(u128::from(multiplier))
            .ok_or_else(|| NudgeError::ArithmeticOverflow("步进倍乘溢出".to_string()))?;
        let rounded = scaled
            .checked_add(den / 2)
            .ok_or_else(|| NudgeError::ArithmeticOverflow("步进舍入溢出".to_string()))?
            / den;
        u64::try_from(rounded)
            .map_err(|_| NudgeError::ArithmeticOverflow("步进采样数超出范围".to_string()))
    }
}

fn gcd_u128(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NudgeRemainderAccumulator {
    numerator: i128,
    denominator: u128,
}

impl NudgeRemainderAccumulator {
    pub fn new() -> Self {
        Self {
            numerator: 0,
            denominator: 1,
        }
    }

    pub fn numerator(&self) -> i128 {
        self.numerator
    }

    pub fn denominator(&self) -> u128 {
        self.denominator
    }

    pub fn reset(&mut self) {
        self.numerator = 0;
        self.denominator = 1;
    }

    pub fn accumulate_step(
        &mut self,
        unit: NudgeUnit,
        direction: NudgeDirection,
        multiplier: u32,
        config: &TimelineNudgeConfig,
    ) -> Result<i128, NudgeError> {
        if multiplier == 0 {
            return Err(NudgeError::InvalidStep(
                "步进倍乘系数必须大于 0".to_string(),
            ));
        }
        let (raw_num, raw_den) = unit.exact_ratio(config)?;
        let scaled_num = raw_num
            .checked_mul(u128::from(multiplier))
            .ok_or_else(|| NudgeError::ArithmeticOverflow("累积步进分子溢出".to_string()))?;
        let g_step = gcd_u128(scaled_num, raw_den);
        let step_num_u = scaled_num / g_step;
        let step_den = raw_den / g_step;

        let step_num_i = i128::try_from(step_num_u).map_err(|_| {
            NudgeError::ArithmeticOverflow("累积步进分子超出有符号范围".to_string())
        })?;
        let signed_step = step_num_i
            .checked_mul(direction.sign())
            .ok_or_else(|| NudgeError::ArithmeticOverflow("累积步进符号运算溢出".to_string()))?;

        let g_den = gcd_u128(self.denominator, step_den);
        let mul_left = step_den / g_den;
        let mul_right = self.denominator / g_den;

        let common_den = self
            .denominator
            .checked_mul(mul_left)
            .ok_or_else(|| NudgeError::ArithmeticOverflow("累积公共分母溢出".to_string()))?;
        let left_i = i128::try_from(mul_left)
            .map_err(|_| NudgeError::ArithmeticOverflow("左侧通分系数溢出".to_string()))?;
        let right_i = i128::try_from(mul_right)
            .map_err(|_| NudgeError::ArithmeticOverflow("右侧通分系数溢出".to_string()))?;
        let total_num = self
            .numerator
            .checked_mul(left_i)
            .and_then(|v| {
                signed_step
                    .checked_mul(right_i)
                    .and_then(|r| v.checked_add(r))
            })
            .ok_or_else(|| NudgeError::ArithmeticOverflow("累积分子求和溢出".to_string()))?;

        let common_den_i = i128::try_from(common_den)
            .map_err(|_| NudgeError::ArithmeticOverflow("公共分母超出有符号范围".to_string()))?;
        let mut whole = total_num / common_den_i;
        let mut rem = total_num % common_den_i;

        let half = common_den_i / 2;
        if rem > half {
            whole = whole
                .checked_add(1)
                .ok_or_else(|| NudgeError::ArithmeticOverflow("整数位移进位溢出".to_string()))?;
            rem = rem
                .checked_sub(common_den_i)
                .ok_or_else(|| NudgeError::ArithmeticOverflow("余数回扣溢出".to_string()))?;
        } else if rem < -half {
            whole = whole
                .checked_sub(1)
                .ok_or_else(|| NudgeError::ArithmeticOverflow("整数位移借位溢出".to_string()))?;
            rem = rem
                .checked_add(common_den_i)
                .ok_or_else(|| NudgeError::ArithmeticOverflow("余数回补溢出".to_string()))?;
        }

        if rem == 0 {
            self.numerator = 0;
            self.denominator = 1;
        } else {
            let g_rem = gcd_u128(rem.unsigned_abs(), common_den);
            let g_rem_i = i128::try_from(g_rem)
                .map_err(|_| NudgeError::ArithmeticOverflow("约分公约数溢出".to_string()))?;
            self.numerator = rem / g_rem_i;
            self.denominator = common_den / g_rem;
        }
        Ok(whole)
    }
}

impl Default for NudgeRemainderAccumulator {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NudgeTargetKind {
    Clip,
    MidiEvent,
    AutomationPoint,
    Marker,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NudgeOperation {
    MovePosition,
    NudgeContent,
    TrimStart,
    TrimEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryClampMode {
    RejectOutOfBounds,
    ClampIndividual,
    ClampSelectionRigid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NudgeLockPolicy {
    RejectIfAnyLocked,
    SkipLockedItems,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClampReason {
    TimelineMin,
    TimelineMax,
    SourceStart,
    SourceEnd,
    MinLength,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeItem {
    pub id: String,
    pub kind: NudgeTargetKind,
    pub track_id: String,
    pub start_sample: u64,
    pub length_samples: u64,
    pub sync_offset_samples: u64,
    pub source_offset_samples: u64,
    pub source_total_samples: Option<u64>,
    pub min_length_samples: u64,
    pub locked: bool,
}

impl NudgeItem {
    pub fn end_sample(&self) -> Result<u64, NudgeError> {
        self.start_sample
            .checked_add(self.length_samples)
            .ok_or_else(|| NudgeError::ArithmeticOverflow("对象结束采样点计算溢出".to_string()))
    }

    pub fn validate(&self, config: &TimelineNudgeConfig) -> Result<(), NudgeError> {
        if self.id.trim().is_empty() {
            return Err(NudgeError::InvalidConfig("对象标识不能为空".to_string()));
        }
        if self.sync_offset_samples > self.length_samples {
            return Err(NudgeError::InvalidConfig(format!(
                "对象 {} 的同步点偏移超出对象长度",
                self.id
            )));
        }
        if self.length_samples < self.min_length_samples {
            return Err(NudgeError::MinLengthViolated {
                item_id: self.id.clone(),
                length: self.length_samples,
                min_length: self.min_length_samples,
            });
        }
        let end = self.end_sample()?;
        if self.start_sample < config.timeline_min_sample || end > config.timeline_max_sample {
            return Err(NudgeError::OutOfBounds {
                item_id: self.id.clone(),
                target: i128::from(self.start_sample),
                min_bound: i128::from(config.timeline_min_sample),
                max_bound: i128::from(config.timeline_max_sample),
            });
        }
        if let Some(total) = self.source_total_samples {
            let src_end = self
                .source_offset_samples
                .checked_add(self.length_samples)
                .ok_or_else(|| NudgeError::ArithmeticOverflow("源媒体终点计算溢出".to_string()))?;
            if src_end > total {
                return Err(NudgeError::SourceBoundsExceeded {
                    item_id: self.id.clone(),
                    detail: format!("源媒体终点 {} 超过总长度 {}", src_end, total),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeItemOutcome {
    pub id: String,
    pub before: NudgeItem,
    pub after: NudgeItem,
    pub applied_delta_samples: i128,
    pub skipped_locked: bool,
    pub clamp_reasons: BTreeSet<ClampReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeBatchReport {
    pub operation: NudgeOperation,
    pub clamp_mode: BoundaryClampMode,
    pub requested_delta_samples: i128,
    pub effective_delta_samples: i128,
    pub outcomes: BTreeMap<String, NudgeItemOutcome>,
    pub clamped_ids: BTreeSet<String>,
    pub skipped_locked_ids: BTreeSet<String>,
    pub remainder_numerator: i128,
    pub remainder_denominator: u128,
}

impl NudgeBatchReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "已处理 {} 个对象，请求位移 {} 采样点，实际公共位移 {} 采样点，钳制 {} 个，跳过锁定 {} 个",
            self.outcomes.len(),
            self.requested_delta_samples,
            self.effective_delta_samples,
            self.clamped_ids.len(),
            self.skipped_locked_ids.len()
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeUndoSnapshot {
    pub before_items: BTreeMap<String, NudgeItem>,
    pub after_items: BTreeMap<String, NudgeItem>,
    pub before_remainder: NudgeRemainderAccumulator,
    pub after_remainder: NudgeRemainderAccumulator,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeSession {
    pub config: TimelineNudgeConfig,
    pub items: BTreeMap<String, NudgeItem>,
    pub remainder: NudgeRemainderAccumulator,
}

impl NudgeSession {
    pub fn new(config: TimelineNudgeConfig) -> Result<Self, NudgeError> {
        config.validate()?;
        Ok(Self {
            config,
            items: BTreeMap::new(),
            remainder: NudgeRemainderAccumulator::new(),
        })
    }

    pub fn insert_item(&mut self, item: NudgeItem) -> Result<(), NudgeError> {
        item.validate(&self.config)?;
        if self.items.contains_key(&item.id) {
            return Err(NudgeError::DuplicateItemId(item.id));
        }
        self.items.insert(item.id.clone(), item);
        Ok(())
    }

    pub fn nudge_selection(
        &mut self,
        selected_ids: &BTreeSet<String>,
        unit: NudgeUnit,
        direction: NudgeDirection,
        multiplier: u32,
        operation: NudgeOperation,
        clamp_mode: BoundaryClampMode,
        lock_policy: NudgeLockPolicy,
    ) -> Result<(NudgeBatchReport, NudgeUndoSnapshot), NudgeError> {
        self.config.validate()?;
        if selected_ids.is_empty() {
            return Err(NudgeError::EmptySelection);
        }

        let mut active_ids = Vec::new();
        let mut skipped_locked_ids = BTreeSet::new();
        for id in selected_ids {
            let item = self
                .items
                .get(id)
                .ok_or_else(|| NudgeError::ItemNotFound(id.clone()))?;
            if item.locked {
                match lock_policy {
                    NudgeLockPolicy::RejectIfAnyLocked => {
                        return Err(NudgeError::LockedItemBlocked(id.clone()));
                    }
                    NudgeLockPolicy::SkipLockedItems => {
                        skipped_locked_ids.insert(id.clone());
                    }
                }
            } else {
                active_ids.push(id.clone());
            }
        }

        let before_remainder = self.remainder;
        let mut working_remainder = self.remainder;
        let requested_delta = if active_ids.is_empty() {
            0
        } else {
            match unit {
                NudgeUnit::GridDivision { grid_step_samples } => {
                    if active_ids.len() == 1 && matches!(operation, NudgeOperation::MovePosition) {
                        let first = self
                            .items
                            .get(&active_ids[0])
                            .ok_or_else(|| NudgeError::ItemNotFound(active_ids[0].clone()))?;
                        let snapped = snap_nudge_to_grid(
                            first.start_sample,
                            grid_step_samples,
                            self.config.grid_origin_sample,
                            direction,
                        )?;
                        let delta = i128::from(snapped) - i128::from(first.start_sample);
                        let extra = if multiplier > 1 {
                            i128::from(grid_step_samples)
                                .checked_mul(i128::from(multiplier - 1))
                                .and_then(|v| v.checked_mul(direction.sign()))
                                .ok_or_else(|| {
                                    NudgeError::ArithmeticOverflow("网格倍乘位移溢出".to_string())
                                })?
                        } else {
                            0
                        };
                        delta.checked_add(extra).ok_or_else(|| {
                            NudgeError::ArithmeticOverflow("网格位移相加溢出".to_string())
                        })?
                    } else {
                        working_remainder.accumulate_step(
                            unit,
                            direction,
                            multiplier,
                            &self.config,
                        )?
                    }
                }
                _ => {
                    working_remainder.accumulate_step(unit, direction, multiplier, &self.config)?
                }
            }
        };

        let mut before_items = BTreeMap::new();
        for id in selected_ids {
            let item = self
                .items
                .get(id)
                .ok_or_else(|| NudgeError::ItemNotFound(id.clone()))?;
            before_items.insert(id.clone(), item.clone());
        }

        let effective_delta = match clamp_mode {
            BoundaryClampMode::ClampSelectionRigid => {
                let mut min_allowed = i128::MIN / 4;
                let mut max_allowed = i128::MAX / 4;
                for id in &active_ids {
                    let item = self
                        .items
                        .get(id)
                        .ok_or_else(|| NudgeError::ItemNotFound(id.clone()))?;
                    let (lo, hi) = allowed_delta_bounds(item, operation, &self.config)?;
                    if lo > min_allowed {
                        min_allowed = lo;
                    }
                    if hi < max_allowed {
                        max_allowed = hi;
                    }
                }
                if active_ids.is_empty() {
                    0
                } else if min_allowed > max_allowed {
                    0
                } else {
                    requested_delta.clamp(min_allowed, max_allowed)
                }
            }
            _ => requested_delta,
        };

        let mut after_items = BTreeMap::new();
        let mut outcomes = BTreeMap::new();
        let mut clamped_ids = BTreeSet::new();

        for id in &skipped_locked_ids {
            let item = before_items
                .get(id)
                .ok_or_else(|| NudgeError::ItemNotFound(id.clone()))?
                .clone();
            after_items.insert(id.clone(), item.clone());
            outcomes.insert(
                id.clone(),
                NudgeItemOutcome {
                    id: id.clone(),
                    before: item.clone(),
                    after: item,
                    applied_delta_samples: 0,
                    skipped_locked: true,
                    clamp_reasons: BTreeSet::new(),
                },
            );
        }

        for id in &active_ids {
            let before = before_items
                .get(id)
                .ok_or_else(|| NudgeError::ItemNotFound(id.clone()))?
                .clone();
            let item_delta = match clamp_mode {
                BoundaryClampMode::ClampSelectionRigid => effective_delta,
                _ => requested_delta,
            };
            let (after, applied_delta, mut reasons) =
                apply_item_nudge(&before, operation, item_delta, &self.config, clamp_mode)?;
            if matches!(clamp_mode, BoundaryClampMode::ClampSelectionRigid)
                && effective_delta != requested_delta
            {
                let (lo, hi) = allowed_delta_bounds(&before, operation, &self.config)?;
                if requested_delta < lo && effective_delta == lo {
                    let r = boundary_reason_min(operation);
                    reasons.insert(r);
                } else if requested_delta > hi && effective_delta == hi {
                    let r = boundary_reason_max(operation);
                    reasons.insert(r);
                }
            }
            if !reasons.is_empty() {
                clamped_ids.insert(id.clone());
            }
            after_items.insert(id.clone(), after.clone());
            outcomes.insert(
                id.clone(),
                NudgeItemOutcome {
                    id: id.clone(),
                    before,
                    after,
                    applied_delta_samples: applied_delta,
                    skipped_locked: false,
                    clamp_reasons: reasons,
                },
            );
        }

        for (id, item) in &after_items {
            self.items.insert(id.clone(), item.clone());
        }
        self.remainder = working_remainder;

        let report = NudgeBatchReport {
            operation,
            clamp_mode,
            requested_delta_samples: requested_delta,
            effective_delta_samples: effective_delta,
            outcomes,
            clamped_ids,
            skipped_locked_ids,
            remainder_numerator: self.remainder.numerator(),
            remainder_denominator: self.remainder.denominator(),
        };
        let snapshot = NudgeUndoSnapshot {
            before_items,
            after_items,
            before_remainder,
            after_remainder: self.remainder,
        };
        Ok((report, snapshot))
    }

    pub fn undo_nudge(&mut self, snapshot: &NudgeUndoSnapshot) {
        for (id, item) in &snapshot.before_items {
            self.items.insert(id.clone(), item.clone());
        }
        self.remainder = snapshot.before_remainder;
    }

    pub fn redo_nudge(&mut self, snapshot: &NudgeUndoSnapshot) {
        for (id, item) in &snapshot.after_items {
            self.items.insert(id.clone(), item.clone());
        }
        self.remainder = snapshot.after_remainder;
    }
}

pub fn snap_nudge_to_grid(
    position: u64,
    grid_step_samples: u64,
    origin_sample: u64,
    direction: NudgeDirection,
) -> Result<u64, NudgeError> {
    if grid_step_samples == 0 {
        return Err(NudgeError::InvalidStep(
            "网格步进采样数必须大于 0".to_string(),
        ));
    }
    let rel = i128::from(position) - i128::from(origin_sample);
    let step = i128::from(grid_step_samples);
    let rem = rel.rem_euclid(step);
    let target = match direction {
        NudgeDirection::Right => {
            if rem == 0 {
                rel.checked_add(step)
            } else {
                rel.checked_add(step - rem)
            }
        }
        NudgeDirection::Left => {
            if rem == 0 {
                rel.checked_sub(step)
            } else {
                rel.checked_sub(rem)
            }
        }
    }
    .ok_or_else(|| NudgeError::ArithmeticOverflow("网格吸附目标计算溢出".to_string()))?;
    let abs_pos = target
        .checked_add(i128::from(origin_sample))
        .ok_or_else(|| NudgeError::ArithmeticOverflow("网格绝对位置计算溢出".to_string()))?;
    if abs_pos < 0 {
        Ok(0)
    } else {
        u64::try_from(abs_pos)
            .map_err(|_| NudgeError::ArithmeticOverflow("网格位置超出范围".to_string()))
    }
}

fn boundary_reason_min(operation: NudgeOperation) -> ClampReason {
    match operation {
        NudgeOperation::MovePosition | NudgeOperation::TrimStart => ClampReason::TimelineMin,
        NudgeOperation::NudgeContent => ClampReason::SourceStart,
        NudgeOperation::TrimEnd => ClampReason::MinLength,
    }
}

fn boundary_reason_max(operation: NudgeOperation) -> ClampReason {
    match operation {
        NudgeOperation::MovePosition | NudgeOperation::TrimEnd => ClampReason::TimelineMax,
        NudgeOperation::NudgeContent => ClampReason::SourceEnd,
        NudgeOperation::TrimStart => ClampReason::MinLength,
    }
}

fn allowed_delta_bounds(
    item: &NudgeItem,
    operation: NudgeOperation,
    config: &TimelineNudgeConfig,
) -> Result<(i128, i128), NudgeError> {
    let start = i128::from(item.start_sample);
    let len = i128::from(item.length_samples);
    let end = start + len;
    let t_min = i128::from(config.timeline_min_sample);
    let t_max = i128::from(config.timeline_max_sample);
    let min_len = i128::from(item.min_length_samples);
    let src_off = i128::from(item.source_offset_samples);

    match operation {
        NudgeOperation::MovePosition => Ok((t_min - start, t_max - end)),
        NudgeOperation::NudgeContent => {
            let lo = -src_off;
            let hi = match item.source_total_samples {
                Some(total) => i128::from(total) - src_off - len,
                None => i128::MAX / 4,
            };
            Ok((lo, hi))
        }
        NudgeOperation::TrimStart => {
            let mut lo = t_min - start;
            if item.source_total_samples.is_some() {
                let src_lo = -src_off;
                if src_lo > lo {
                    lo = src_lo;
                }
            }
            let hi = len - min_len;
            Ok((lo, hi))
        }
        NudgeOperation::TrimEnd => {
            let lo = min_len - len;
            let mut hi = t_max - end;
            if let Some(total) = item.source_total_samples {
                let src_hi = i128::from(total) - src_off - len;
                if src_hi < hi {
                    hi = src_hi;
                }
            }
            Ok((lo, hi))
        }
    }
}

fn apply_item_nudge(
    item: &NudgeItem,
    operation: NudgeOperation,
    requested_delta: i128,
    config: &TimelineNudgeConfig,
    clamp_mode: BoundaryClampMode,
) -> Result<(NudgeItem, i128, BTreeSet<ClampReason>), NudgeError> {
    let mut after = item.clone();
    let mut reasons = BTreeSet::new();
    let t_min = i128::from(config.timeline_min_sample);
    let t_max = i128::from(config.timeline_max_sample);
    let start = i128::from(item.start_sample);
    let len = i128::from(item.length_samples);
    let min_len = i128::from(item.min_length_samples);
    let src_off = i128::from(item.source_offset_samples);

    let applied_delta = match operation {
        NudgeOperation::MovePosition => {
            let raw_start = start
                .checked_add(requested_delta)
                .ok_or_else(|| NudgeError::ArithmeticOverflow("移动起点计算溢出".to_string()))?;
            let max_start = t_max - len;
            let final_start = if raw_start < t_min {
                if matches!(clamp_mode, BoundaryClampMode::RejectOutOfBounds) {
                    return Err(NudgeError::OutOfBounds {
                        item_id: item.id.clone(),
                        target: raw_start,
                        min_bound: t_min,
                        max_bound: max_start,
                    });
                }
                reasons.insert(ClampReason::TimelineMin);
                t_min
            } else if raw_start > max_start {
                if matches!(clamp_mode, BoundaryClampMode::RejectOutOfBounds) {
                    return Err(NudgeError::OutOfBounds {
                        item_id: item.id.clone(),
                        target: raw_start,
                        min_bound: t_min,
                        max_bound: max_start,
                    });
                }
                reasons.insert(ClampReason::TimelineMax);
                max_start
            } else {
                raw_start
            };
            after.start_sample = u64::try_from(final_start)
                .map_err(|_| NudgeError::ArithmeticOverflow("最终起点超出范围".to_string()))?;
            final_start - start
        }
        NudgeOperation::NudgeContent => {
            let raw_off = src_off.checked_add(requested_delta).ok_or_else(|| {
                NudgeError::ArithmeticOverflow("内容滑移偏移计算溢出".to_string())
            })?;
            let max_off = match item.source_total_samples {
                Some(total) => i128::from(total) - len,
                None => i128::MAX / 4,
            };
            let final_off = if raw_off < 0 {
                if matches!(clamp_mode, BoundaryClampMode::RejectOutOfBounds) {
                    return Err(NudgeError::SourceBoundsExceeded {
                        item_id: item.id.clone(),
                        detail: "内容向左滑移超出源媒体起点 0".to_string(),
                    });
                }
                reasons.insert(ClampReason::SourceStart);
                0
            } else if raw_off > max_off {
                if matches!(clamp_mode, BoundaryClampMode::RejectOutOfBounds) {
                    return Err(NudgeError::SourceBoundsExceeded {
                        item_id: item.id.clone(),
                        detail: format!("内容向右滑移偏移 {} 超出上限 {}", raw_off, max_off),
                    });
                }
                reasons.insert(ClampReason::SourceEnd);
                max_off
            } else {
                raw_off
            };
            after.source_offset_samples = u64::try_from(final_off)
                .map_err(|_| NudgeError::ArithmeticOverflow("最终源偏移超出范围".to_string()))?;
            final_off - src_off
        }
        NudgeOperation::TrimStart => {
            let mut min_delta = t_min - start;
            let mut min_reason = ClampReason::TimelineMin;
            if item.source_total_samples.is_some() && -src_off > min_delta {
                min_delta = -src_off;
                min_reason = ClampReason::SourceStart;
            }
            let max_delta = len - min_len;
            let final_delta = if requested_delta < min_delta {
                if matches!(clamp_mode, BoundaryClampMode::RejectOutOfBounds) {
                    return match min_reason {
                        ClampReason::SourceStart => Err(NudgeError::SourceBoundsExceeded {
                            item_id: item.id.clone(),
                            detail: "左裁剪扩展超出源媒体起点".to_string(),
                        }),
                        _ => Err(NudgeError::OutOfBounds {
                            item_id: item.id.clone(),
                            target: start + requested_delta,
                            min_bound: t_min,
                            max_bound: start + max_delta,
                        }),
                    };
                }
                reasons.insert(min_reason);
                min_delta
            } else if requested_delta > max_delta {
                if matches!(clamp_mode, BoundaryClampMode::RejectOutOfBounds) {
                    let attempted = (len - requested_delta).max(0);
                    return Err(NudgeError::MinLengthViolated {
                        item_id: item.id.clone(),
                        length: u64::try_from(attempted).unwrap_or(0),
                        min_length: item.min_length_samples,
                    });
                }
                reasons.insert(ClampReason::MinLength);
                max_delta
            } else {
                requested_delta
            };
            after.start_sample = u64::try_from(start + final_delta)
                .map_err(|_| NudgeError::ArithmeticOverflow("左裁剪起点超出范围".to_string()))?;
            after.length_samples = u64::try_from(len - final_delta)
                .map_err(|_| NudgeError::ArithmeticOverflow("左裁剪长度超出范围".to_string()))?;
            if item.source_total_samples.is_some() {
                after.source_offset_samples =
                    u64::try_from(src_off + final_delta).map_err(|_| {
                        NudgeError::ArithmeticOverflow("左裁剪源偏移超出范围".to_string())
                    })?;
            }
            if after.sync_offset_samples > after.length_samples {
                after.sync_offset_samples = after.length_samples;
            }
            final_delta
        }
        NudgeOperation::TrimEnd => {
            let min_delta = min_len - len;
            let mut max_delta = t_max - (start + len);
            let mut max_reason = ClampReason::TimelineMax;
            if let Some(total) = item.source_total_samples {
                let src_hi = i128::from(total) - src_off - len;
                if src_hi < max_delta {
                    max_delta = src_hi;
                    max_reason = ClampReason::SourceEnd;
                }
            }
            let final_delta = if requested_delta < min_delta {
                if matches!(clamp_mode, BoundaryClampMode::RejectOutOfBounds) {
                    let attempted = (len + requested_delta).max(0);
                    return Err(NudgeError::MinLengthViolated {
                        item_id: item.id.clone(),
                        length: u64::try_from(attempted).unwrap_or(0),
                        min_length: item.min_length_samples,
                    });
                }
                reasons.insert(ClampReason::MinLength);
                min_delta
            } else if requested_delta > max_delta {
                if matches!(clamp_mode, BoundaryClampMode::RejectOutOfBounds) {
                    return match max_reason {
                        ClampReason::SourceEnd => Err(NudgeError::SourceBoundsExceeded {
                            item_id: item.id.clone(),
                            detail: "右裁剪扩展超出源媒体总长度".to_string(),
                        }),
                        _ => Err(NudgeError::OutOfBounds {
                            item_id: item.id.clone(),
                            target: start + len + requested_delta,
                            min_bound: start + min_len,
                            max_bound: t_max,
                        }),
                    };
                }
                reasons.insert(max_reason);
                max_delta
            } else {
                requested_delta
            };
            after.length_samples = u64::try_from(len + final_delta)
                .map_err(|_| NudgeError::ArithmeticOverflow("右裁剪长度超出范围".to_string()))?;
            if after.sync_offset_samples > after.length_samples {
                after.sync_offset_samples = after.length_samples;
            }
            final_delta
        }
    };

    Ok((after, applied_delta, reasons))
}

#[cfg(test)]
mod tests;
