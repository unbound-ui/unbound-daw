use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MAX_SUBFRAMES_PER_FRAME: u16 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NudgeSpecError {
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidSubframesPerFrame { subframes: u16 },
    InvalidStepMagnitude,
    InvalidGridInterval,
    InvalidSnapTolerance,
    InvalidClipDuration { clip_id: String },
    ClipNotFound { clip_id: String },
    DuplicateClipId { clip_id: String },
    LockedClip { clip_id: String },
    ArithmeticOverflow { context: String },
    NegativePositionNotAllowed { clip_id: String },
    ZeroBatchSelection,
    InvalidTimecodeRate,
    InvalidTickParameters,
}

impl fmt::Display for NudgeSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "无效采样率：{} Hz，必须为大于 0 且不超过 {} Hz 的有效值",
                    sample_rate_hz, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::InvalidSubframesPerFrame { subframes } => {
                write!(
                    f,
                    "无效每帧子帧数：{}，必须在 1 至 {} 之间",
                    subframes, MAX_SUBFRAMES_PER_FRAME
                )
            }
            Self::InvalidStepMagnitude => write!(f, "微移步长及倍率必须大于 0"),
            Self::InvalidGridInterval => write!(f, "网格对齐间隔必须大于 0"),
            Self::InvalidSnapTolerance => {
                write!(f, "网格吸附容差不可超过半个网格间隔")
            }
            Self::InvalidClipDuration { clip_id } => {
                write!(f, "片段 {} 的持续时间必须大于 0", clip_id)
            }
            Self::ClipNotFound { clip_id } => write!(f, "未找到片段：{}", clip_id),
            Self::DuplicateClipId { clip_id } => write!(f, "重复的片段标识：{}", clip_id),
            Self::LockedClip { clip_id } => {
                write!(f, "片段 {} 处于锁定状态，禁止微移", clip_id)
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "时间轴位置计算发生数值溢出：{}", context)
            }
            Self::NegativePositionNotAllowed { clip_id } => {
                write!(f, "片段 {} 微移后起始位置不能为负数", clip_id)
            }
            Self::ZeroBatchSelection => write!(f, "批处理微移目标列表不能为空"),
            Self::InvalidTimecodeRate => {
                write!(f, "无效时间码帧率：分子与分母必须大于 0")
            }
            Self::InvalidTickParameters => {
                write!(f, "无效拍号步进参数：PPQ 与 BPM 必须大于 0")
            }
        }
    }
}

impl Error for NudgeSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimecodeRate {
    Fps24,
    Fps25,
    Fps29_97NonDrop,
    Fps29_97Drop,
    Fps30,
    Fps50,
    Fps59_94,
    Fps60,
    Custom { numerator: u32, denominator: u32 },
}

impl TimecodeRate {
    pub fn validate(self) -> Result<(), NudgeSpecError> {
        let (num, den) = self.rational();
        if num == 0 || den == 0 {
            return Err(NudgeSpecError::InvalidTimecodeRate);
        }
        Ok(())
    }

    pub fn rational(self) -> (u128, u128) {
        match self {
            Self::Fps24 => (24, 1),
            Self::Fps25 => (25, 1),
            Self::Fps29_97NonDrop | Self::Fps29_97Drop => (30_000, 1_001),
            Self::Fps30 => (30, 1),
            Self::Fps50 => (50, 1),
            Self::Fps59_94 => (60_000, 1_001),
            Self::Fps60 => (60, 1),
            Self::Custom {
                numerator,
                denominator,
            } => (u128::from(numerator), u128::from(denominator)),
        }
    }

    pub fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps29_97Drop)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NudgeUnit {
    Samples(u64),
    Milliseconds(u64),
    Microseconds(u64),
    TimecodeFrames {
        frames: u64,
        subframes: u64,
        rate: TimecodeRate,
        subframes_per_frame: u16,
    },
    Ticks {
        ticks: u64,
        ppq: u32,
        bpm_milli: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapMode {
    Off,
    AbsoluteGrid,
    RelativeOffset,
    Magnetic { tolerance_samples: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoundingMode {
    Nearest,
    Floor,
    Ceil,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryPolicy {
    ClampToZero,
    RejectNegative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NudgeRejectionReason {
    Locked,
    NegativePosition,
    Overflow,
    NotFound,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodePosition {
    pub hours: u32,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u32,
    pub subframes: u16,
    pub rate: TimecodeRate,
    pub subframes_per_frame: u16,
}

impl TimecodePosition {
    pub fn to_samples(
        self,
        sample_rate_hz: u32,
        rounding: RoundingMode,
    ) -> Result<u64, NudgeSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_subframes_per_frame(self.subframes_per_frame)?;
        self.rate.validate()?;

        let nominal_fps = nominal_frames_per_second(self.rate)?;
        let total_whole_seconds = u128::from(self.hours)
            .checked_mul(3_600)
            .and_then(|v| v.checked_add(u128::from(self.minutes) * 60))
            .and_then(|v| v.checked_add(u128::from(self.seconds)))
            .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                context: String::from("时间码秒数换算"),
            })?;

        let raw_frames = total_whole_seconds
            .checked_mul(nominal_fps)
            .and_then(|v| v.checked_add(u128::from(self.frames)))
            .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                context: String::from("时间码帧数换算"),
            })?;

        let adjusted_frames = if self.rate.is_drop_frame() {
            let total_minutes = u128::from(self.hours) * 60 + u128::from(self.minutes);
            let dropped = 2 * (total_minutes - total_minutes / 10);
            raw_frames
                .checked_sub(dropped)
                .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                    context: String::from("丢帧时间码校准"),
                })?
        } else {
            raw_frames
        };

        let spf = u128::from(self.subframes_per_frame);
        let total_subframes = adjusted_frames
            .checked_mul(spf)
            .and_then(|v| v.checked_add(u128::from(self.subframes)))
            .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                context: String::from("时间码子帧换算"),
            })?;

        let (rate_num, rate_den) = self.rate.rational();
        let numerator = total_subframes
            .checked_mul(rate_den)
            .and_then(|v| v.checked_mul(u128::from(sample_rate_hz)))
            .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                context: String::from("时间码到采样换算"),
            })?;
        let denominator =
            rate_num
                .checked_mul(spf)
                .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                    context: String::from("时间码分母计算"),
                })?;

        let rounded = div_round_u128(numerator, denominator, rounding)?;
        u64::try_from(rounded).map_err(|_| NudgeSpecError::ArithmeticOverflow {
            context: String::from("时间码采样值超出范围"),
        })
    }

    pub fn from_samples(
        samples: u64,
        sample_rate_hz: u32,
        rate: TimecodeRate,
        subframes_per_frame: u16,
    ) -> Result<Self, NudgeSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_subframes_per_frame(subframes_per_frame)?;
        rate.validate()?;

        let (rate_num, rate_den) = rate.rational();
        let spf = u128::from(subframes_per_frame);
        let numerator = u128::from(samples)
            .checked_mul(rate_num)
            .and_then(|v| v.checked_mul(spf))
            .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                context: String::from("采样到时间码子帧换算"),
            })?;
        let denominator = rate_den
            .checked_mul(u128::from(sample_rate_hz))
            .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                context: String::from("采样到时间码分母计算"),
            })?;

        let total_subframes = div_round_u128(numerator, denominator, RoundingMode::Nearest)?;
        let whole_frames = total_subframes / spf;
        let subframes = u16::try_from(total_subframes % spf).map_err(|_| {
            NudgeSpecError::ArithmeticOverflow {
                context: String::from("子帧余数超出范围"),
            }
        })?;

        let display_frames = if rate.is_drop_frame() {
            let ten_min_frames = 17_982u128;
            let per_min_frames = 1_798u128;
            let d = whole_frames / ten_min_frames;
            let m = whole_frames % ten_min_frames;
            if m >= 2 {
                whole_frames + 18 * d + 2 * ((m - 2) / per_min_frames)
            } else {
                whole_frames + 18 * d
            }
        } else {
            whole_frames
        };

        let nominal_fps = nominal_frames_per_second(rate)?;
        let frames = u32::try_from(display_frames % nominal_fps).map_err(|_| {
            NudgeSpecError::ArithmeticOverflow {
                context: String::from("帧余数超出范围"),
            }
        })?;
        let total_seconds = display_frames / nominal_fps;
        let seconds =
            u8::try_from(total_seconds % 60).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                context: String::from("秒余数超出范围"),
            })?;
        let total_minutes = total_seconds / 60;
        let minutes =
            u8::try_from(total_minutes % 60).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                context: String::from("分余数超出范围"),
            })?;
        let hours =
            u32::try_from(total_minutes / 60).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                context: String::from("小时数超出范围"),
            })?;

        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            subframes,
            rate,
            subframes_per_frame,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSpec {
    pub interval_samples: u64,
    pub origin_samples: u64,
    pub snap_mode: SnapMode,
}

impl GridSpec {
    pub fn disabled() -> Self {
        Self {
            interval_samples: 1,
            origin_samples: 0,
            snap_mode: SnapMode::Off,
        }
    }

    pub fn validate(&self) -> Result<(), NudgeSpecError> {
        if matches!(self.snap_mode, SnapMode::Off) {
            return Ok(());
        }
        if self.interval_samples == 0 {
            return Err(NudgeSpecError::InvalidGridInterval);
        }
        if let SnapMode::Magnetic { tolerance_samples } = self.snap_mode
            && tolerance_samples > self.interval_samples / 2
        {
            return Err(NudgeSpecError::InvalidSnapTolerance);
        }
        Ok(())
    }

    pub fn snap_position(
        &self,
        original_pos: u64,
        candidate_pos: i128,
        rounding: RoundingMode,
    ) -> Result<(u64, bool), NudgeSpecError> {
        self.validate()?;
        if candidate_pos < 0 {
            return Ok((0, false));
        }
        let candidate_u64 =
            u64::try_from(candidate_pos).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                context: String::from("候选对齐位置超出 u64 范围"),
            })?;

        match self.snap_mode {
            SnapMode::Off => Ok((candidate_u64, false)),
            SnapMode::AbsoluteGrid => {
                let snapped = quantize_to_grid(
                    candidate_u64,
                    self.interval_samples,
                    self.origin_samples,
                    rounding,
                )?;
                Ok((snapped, snapped != candidate_u64))
            }
            SnapMode::RelativeOffset => {
                let delta = candidate_pos - i128::from(original_pos);
                let interval = i128::from(self.interval_samples);
                let abs_delta = delta.unsigned_abs();
                let quantized_abs = div_round_u128(abs_delta, interval.unsigned_abs(), rounding)?
                    .checked_mul(interval.unsigned_abs())
                    .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                        context: String::from("相对网格偏移量化"),
                    })?;
                let signed_quantized = if delta < 0 {
                    -i128::try_from(quantized_abs).map_err(|_| {
                        NudgeSpecError::ArithmeticOverflow {
                            context: String::from("相对偏移符号转换"),
                        }
                    })?
                } else {
                    i128::try_from(quantized_abs).map_err(|_| {
                        NudgeSpecError::ArithmeticOverflow {
                            context: String::from("相对偏移符号转换"),
                        }
                    })?
                };
                let target = i128::from(original_pos) + signed_quantized;
                if target < 0 {
                    Ok((0, true))
                } else {
                    let target_u64 =
                        u64::try_from(target).map_err(|_| NudgeSpecError::ArithmeticOverflow {
                            context: String::from("相对对齐目标超出 u64 范围"),
                        })?;
                    Ok((target_u64, target_u64 != candidate_u64))
                }
            }
            SnapMode::Magnetic { tolerance_samples } => {
                let nearest = quantize_to_grid(
                    candidate_u64,
                    self.interval_samples,
                    self.origin_samples,
                    RoundingMode::Nearest,
                )?;
                let distance = nearest.abs_diff(candidate_u64);
                if distance <= tolerance_samples {
                    Ok((nearest, nearest != candidate_u64))
                } else {
                    Ok((candidate_u64, false))
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NudgeStepConfig {
    pub sample_rate_hz: u32,
    pub unit: NudgeUnit,
    pub multiplier: u32,
    pub rounding: RoundingMode,
    pub boundary_policy: BoundaryPolicy,
    pub grid: GridSpec,
}

impl NudgeStepConfig {
    pub fn validate(&self) -> Result<(), NudgeSpecError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.multiplier == 0 {
            return Err(NudgeSpecError::InvalidStepMagnitude);
        }
        match self.unit {
            NudgeUnit::Samples(n) | NudgeUnit::Milliseconds(n) | NudgeUnit::Microseconds(n) => {
                if n == 0 {
                    return Err(NudgeSpecError::InvalidStepMagnitude);
                }
            }
            NudgeUnit::TimecodeFrames {
                frames,
                subframes,
                rate,
                subframes_per_frame,
            } => {
                rate.validate()?;
                validate_subframes_per_frame(subframes_per_frame)?;
                if frames == 0 && subframes == 0 {
                    return Err(NudgeSpecError::InvalidStepMagnitude);
                }
            }
            NudgeUnit::Ticks {
                ticks,
                ppq,
                bpm_milli,
            } => {
                if ticks == 0 {
                    return Err(NudgeSpecError::InvalidStepMagnitude);
                }
                if ppq == 0 || bpm_milli == 0 {
                    return Err(NudgeSpecError::InvalidTickParameters);
                }
            }
        }
        self.grid.validate()?;
        Ok(())
    }

    pub fn step_in_samples(&self) -> Result<u64, NudgeSpecError> {
        self.validate()?;
        let base_step = match self.unit {
            NudgeUnit::Samples(samples) => samples,
            NudgeUnit::Milliseconds(ms) => {
                milliseconds_to_samples_round(ms, self.sample_rate_hz, self.rounding)?
            }
            NudgeUnit::Microseconds(us) => {
                microseconds_to_samples_round(us, self.sample_rate_hz, self.rounding)?
            }
            NudgeUnit::TimecodeFrames {
                frames,
                subframes,
                rate,
                subframes_per_frame,
            } => subframe_step_to_samples(
                frames,
                subframes,
                rate,
                subframes_per_frame,
                self.sample_rate_hz,
                self.rounding,
            )?,
            NudgeUnit::Ticks {
                ticks,
                ppq,
                bpm_milli,
            } => ticks_to_samples_round(ticks, ppq, bpm_milli, self.sample_rate_hz, self.rounding)?,
        };
        let scaled = u128::from(base_step)
            .checked_mul(u128::from(self.multiplier))
            .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                context: String::from("微移倍率乘算"),
            })?;
        u64::try_from(scaled).map_err(|_| NudgeSpecError::ArithmeticOverflow {
            context: String::from("微移步长超出 u64 范围"),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineClip {
    pub id: String,
    pub track_id: String,
    pub start_samples: u64,
    pub duration_samples: u64,
    pub locked: bool,
    pub group_id: Option<String>,
}

impl TimelineClip {
    pub fn end_samples(&self) -> Result<u64, NudgeSpecError> {
        self.start_samples
            .checked_add(self.duration_samples)
            .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                context: format!("片段 {} 结束位置计算", self.id),
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeOutcome {
    pub clip_id: String,
    pub previous_start: u64,
    pub new_start: u64,
    pub applied_delta: i128,
    pub snapped_to_grid: bool,
    pub clamped_to_zero: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NudgeHistoryEntry {
    pub sequence: u64,
    pub direction: NudgeDirection,
    pub step_samples: u64,
    pub outcomes: Vec<NudgeOutcome>,
    pub skipped: BTreeMap<String, NudgeRejectionReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchNudgeReport {
    pub applied_count: usize,
    pub skipped_count: usize,
    pub outcomes: Vec<NudgeOutcome>,
    pub skipped: BTreeMap<String, NudgeRejectionReason>,
    pub total_abs_delta_samples: u128,
    pub snapped_count: usize,
}

#[derive(Debug, Clone)]
pub struct TimelineNudgeSession {
    sample_rate_hz: u32,
    clips: BTreeMap<String, TimelineClip>,
    selected_ids: BTreeSet<String>,
    history: Vec<NudgeHistoryEntry>,
    redo_stack: Vec<NudgeHistoryEntry>,
    next_sequence: u64,
}

impl TimelineNudgeSession {
    pub fn new(sample_rate_hz: u32) -> Result<Self, NudgeSpecError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            clips: BTreeMap::new(),
            selected_ids: BTreeSet::new(),
            history: Vec::new(),
            redo_stack: Vec::new(),
            next_sequence: 1,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn insert_clip(&mut self, clip: TimelineClip) -> Result<(), NudgeSpecError> {
        if clip.duration_samples == 0 {
            return Err(NudgeSpecError::InvalidClipDuration { clip_id: clip.id });
        }
        if self.clips.contains_key(&clip.id) {
            return Err(NudgeSpecError::DuplicateClipId { clip_id: clip.id });
        }
        let _ = clip.end_samples()?;
        self.clips.insert(clip.id.clone(), clip);
        Ok(())
    }

    pub fn select_clip(&mut self, clip_id: &str) -> Result<(), NudgeSpecError> {
        if !self.clips.contains_key(clip_id) {
            return Err(NudgeSpecError::ClipNotFound {
                clip_id: clip_id.to_owned(),
            });
        }
        self.selected_ids.insert(clip_id.to_owned());
        Ok(())
    }

    pub fn select_group(&mut self, group_id: &str) -> usize {
        let mut added = 0usize;
        for (id, clip) in &self.clips {
            if clip.group_id.as_deref() == Some(group_id) && self.selected_ids.insert(id.clone()) {
                added += 1;
            }
        }
        added
    }

    pub fn clear_selection(&mut self) {
        self.selected_ids.clear();
    }

    pub fn clip(&self, clip_id: &str) -> Option<&TimelineClip> {
        self.clips.get(clip_id)
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn selection_count(&self) -> usize {
        self.selected_ids.len()
    }

    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn nudge_clip(
        &mut self,
        clip_id: &str,
        direction: NudgeDirection,
        config: &NudgeStepConfig,
    ) -> Result<NudgeOutcome, NudgeSpecError> {
        let step_samples = config.step_in_samples()?;
        let previous_start = {
            let clip = self
                .clips
                .get(clip_id)
                .ok_or_else(|| NudgeSpecError::ClipNotFound {
                    clip_id: clip_id.to_owned(),
                })?;
            if clip.locked {
                return Err(NudgeSpecError::LockedClip {
                    clip_id: clip_id.to_owned(),
                });
            }
            clip.start_samples
        };

        let (new_start, snapped_to_grid, clamped_to_zero) = compute_nudge_target(
            previous_start,
            direction,
            step_samples,
            &config.grid,
            config.rounding,
            config.boundary_policy,
            clip_id,
        )?;
        let applied_delta = i128::from(new_start) - i128::from(previous_start);

        if let Some(clip) = self.clips.get_mut(clip_id) {
            clip.start_samples = new_start;
        }

        let outcome = NudgeOutcome {
            clip_id: clip_id.to_owned(),
            previous_start,
            new_start,
            applied_delta,
            snapped_to_grid,
            clamped_to_zero,
        };

        let entry = NudgeHistoryEntry {
            sequence: self.next_sequence,
            direction,
            step_samples,
            outcomes: vec![outcome.clone()],
            skipped: BTreeMap::new(),
        };
        self.next_sequence = self.next_sequence.saturating_add(1);
        self.history.push(entry);
        self.redo_stack.clear();

        Ok(outcome)
    }

    pub fn nudge_selected(
        &mut self,
        direction: NudgeDirection,
        config: &NudgeStepConfig,
    ) -> Result<BatchNudgeReport, NudgeSpecError> {
        if self.selected_ids.is_empty() {
            return Err(NudgeSpecError::ZeroBatchSelection);
        }
        let ids: Vec<String> = self.selected_ids.iter().cloned().collect();
        self.nudge_ids(&ids, direction, config)
    }

    pub fn nudge_ids(
        &mut self,
        clip_ids: &[String],
        direction: NudgeDirection,
        config: &NudgeStepConfig,
    ) -> Result<BatchNudgeReport, NudgeSpecError> {
        if clip_ids.is_empty() {
            return Err(NudgeSpecError::ZeroBatchSelection);
        }
        let step_samples = config.step_in_samples()?;
        let mut unique_ids = BTreeSet::new();
        for id in clip_ids {
            unique_ids.insert(id.clone());
        }

        let mut outcomes = Vec::new();
        let mut skipped = BTreeMap::new();
        let mut total_abs_delta_samples = 0u128;
        let mut snapped_count = 0usize;

        for id in unique_ids {
            let previous_start = match self.clips.get(&id) {
                None => {
                    skipped.insert(id, NudgeRejectionReason::NotFound);
                    continue;
                }
                Some(clip) if clip.locked => {
                    skipped.insert(id, NudgeRejectionReason::Locked);
                    continue;
                }
                Some(clip) => clip.start_samples,
            };

            let target_result = compute_nudge_target(
                previous_start,
                direction,
                step_samples,
                &config.grid,
                config.rounding,
                config.boundary_policy,
                &id,
            );
            let (new_start, snapped_to_grid, clamped_to_zero) = match target_result {
                Ok(values) => values,
                Err(NudgeSpecError::NegativePositionNotAllowed { .. }) => {
                    skipped.insert(id, NudgeRejectionReason::NegativePosition);
                    continue;
                }
                Err(_) => {
                    skipped.insert(id, NudgeRejectionReason::Overflow);
                    continue;
                }
            };

            let applied_delta = i128::from(new_start) - i128::from(previous_start);
            if let Some(clip) = self.clips.get_mut(&id) {
                clip.start_samples = new_start;
            }
            if snapped_to_grid {
                snapped_count += 1;
            }
            total_abs_delta_samples =
                total_abs_delta_samples.saturating_add(applied_delta.unsigned_abs());
            outcomes.push(NudgeOutcome {
                clip_id: id,
                previous_start,
                new_start,
                applied_delta,
                snapped_to_grid,
                clamped_to_zero,
            });
        }

        if !outcomes.is_empty() {
            let entry = NudgeHistoryEntry {
                sequence: self.next_sequence,
                direction,
                step_samples,
                outcomes: outcomes.clone(),
                skipped: skipped.clone(),
            };
            self.next_sequence = self.next_sequence.saturating_add(1);
            self.history.push(entry);
            self.redo_stack.clear();
        }

        Ok(BatchNudgeReport {
            applied_count: outcomes.len(),
            skipped_count: skipped.len(),
            outcomes,
            skipped,
            total_abs_delta_samples,
            snapped_count,
        })
    }

    pub fn undo_last(&mut self) -> Option<NudgeHistoryEntry> {
        let entry = self.history.pop()?;
        for outcome in entry.outcomes.iter().rev() {
            if let Some(clip) = self.clips.get_mut(&outcome.clip_id) {
                clip.start_samples = outcome.previous_start;
            }
        }
        self.redo_stack.push(entry.clone());
        Some(entry)
    }

    pub fn redo_last(&mut self) -> Option<NudgeHistoryEntry> {
        let entry = self.redo_stack.pop()?;
        for outcome in &entry.outcomes {
            if let Some(clip) = self.clips.get_mut(&outcome.clip_id) {
                clip.start_samples = outcome.new_start;
            }
        }
        self.history.push(entry.clone());
        Some(entry)
    }
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), NudgeSpecError> {
    if sample_rate_hz == 0 || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(NudgeSpecError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

pub fn validate_subframes_per_frame(subframes: u16) -> Result<(), NudgeSpecError> {
    if subframes == 0 || subframes > MAX_SUBFRAMES_PER_FRAME {
        return Err(NudgeSpecError::InvalidSubframesPerFrame { subframes });
    }
    Ok(())
}

pub fn div_round_u128(
    numerator: u128,
    denominator: u128,
    rounding: RoundingMode,
) -> Result<u128, NudgeSpecError> {
    if denominator == 0 {
        return Err(NudgeSpecError::ArithmeticOverflow {
            context: String::from("除数为零"),
        });
    }
    let quotient = numerator / denominator;
    let remainder = numerator % denominator;
    let result = match rounding {
        RoundingMode::Floor => quotient,
        RoundingMode::Ceil => {
            if remainder > 0 {
                quotient
                    .checked_add(1)
                    .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                        context: String::from("向上取整溢出"),
                    })?
            } else {
                quotient
            }
        }
        RoundingMode::Nearest => {
            let doubled = remainder.checked_mul(2);
            let should_round_up = match doubled {
                Some(v) => v >= denominator,
                None => remainder >= denominator - remainder,
            };
            if should_round_up {
                quotient
                    .checked_add(1)
                    .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                        context: String::from("四舍五入溢出"),
                    })?
            } else {
                quotient
            }
        }
    };
    Ok(result)
}

pub fn milliseconds_to_samples_round(
    ms: u64,
    sample_rate_hz: u32,
    rounding: RoundingMode,
) -> Result<u64, NudgeSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    let numerator = u128::from(ms)
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
            context: String::from("毫秒转采样分子计算"),
        })?;
    let rounded = div_round_u128(numerator, 1_000, rounding)?;
    u64::try_from(rounded).map_err(|_| NudgeSpecError::ArithmeticOverflow {
        context: String::from("毫秒转采样结果超出 u64 范围"),
    })
}

pub fn microseconds_to_samples_round(
    us: u64,
    sample_rate_hz: u32,
    rounding: RoundingMode,
) -> Result<u64, NudgeSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    let numerator = u128::from(us)
        .checked_mul(u128::from(sample_rate_hz))
        .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
            context: String::from("微秒转采样分子计算"),
        })?;
    let rounded = div_round_u128(numerator, 1_000_000, rounding)?;
    u64::try_from(rounded).map_err(|_| NudgeSpecError::ArithmeticOverflow {
        context: String::from("微秒转采样结果超出 u64 范围"),
    })
}

pub fn samples_to_milliseconds_round(
    samples: u64,
    sample_rate_hz: u32,
    rounding: RoundingMode,
) -> Result<u64, NudgeSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    let numerator = u128::from(samples).checked_mul(1_000).ok_or_else(|| {
        NudgeSpecError::ArithmeticOverflow {
            context: String::from("采样转毫秒分子计算"),
        }
    })?;
    let rounded = div_round_u128(numerator, u128::from(sample_rate_hz), rounding)?;
    u64::try_from(rounded).map_err(|_| NudgeSpecError::ArithmeticOverflow {
        context: String::from("采样转毫秒结果超出 u64 范围"),
    })
}

pub fn subframe_step_to_samples(
    frames: u64,
    subframes: u64,
    rate: TimecodeRate,
    subframes_per_frame: u16,
    sample_rate_hz: u32,
    rounding: RoundingMode,
) -> Result<u64, NudgeSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_subframes_per_frame(subframes_per_frame)?;
    rate.validate()?;

    let spf = u128::from(subframes_per_frame);
    let total_subframes = u128::from(frames)
        .checked_mul(spf)
        .and_then(|v| v.checked_add(u128::from(subframes)))
        .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
            context: String::from("子帧总数计算"),
        })?;
    let (rate_num, rate_den) = rate.rational();
    let numerator = total_subframes
        .checked_mul(rate_den)
        .and_then(|v| v.checked_mul(u128::from(sample_rate_hz)))
        .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
            context: String::from("子帧转采样分子计算"),
        })?;
    let denominator =
        rate_num
            .checked_mul(spf)
            .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                context: String::from("子帧转采样分母计算"),
            })?;
    let rounded = div_round_u128(numerator, denominator, rounding)?;
    u64::try_from(rounded).map_err(|_| NudgeSpecError::ArithmeticOverflow {
        context: String::from("子帧转采样结果超出 u64 范围"),
    })
}

pub fn ticks_to_samples_round(
    ticks: u64,
    ppq: u32,
    bpm_milli: u32,
    sample_rate_hz: u32,
    rounding: RoundingMode,
) -> Result<u64, NudgeSpecError> {
    validate_sample_rate(sample_rate_hz)?;
    if ppq == 0 || bpm_milli == 0 {
        return Err(NudgeSpecError::InvalidTickParameters);
    }
    let numerator = u128::from(ticks)
        .checked_mul(60_000)
        .and_then(|v| v.checked_mul(u128::from(sample_rate_hz)))
        .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
            context: String::from("拍号 tick 转采样分子计算"),
        })?;
    let denominator = u128::from(ppq)
        .checked_mul(u128::from(bpm_milli))
        .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
            context: String::from("拍号 tick 转采样分母计算"),
        })?;
    let rounded = div_round_u128(numerator, denominator, rounding)?;
    u64::try_from(rounded).map_err(|_| NudgeSpecError::ArithmeticOverflow {
        context: String::from("拍号 tick 转采样结果超出 u64 范围"),
    })
}

pub fn quantize_to_grid(
    position: u64,
    interval: u64,
    origin: u64,
    rounding: RoundingMode,
) -> Result<u64, NudgeSpecError> {
    if interval == 0 {
        return Err(NudgeSpecError::InvalidGridInterval);
    }
    let interval_u128 = u128::from(interval);
    if position >= origin {
        let offset = u128::from(position - origin);
        let index = div_round_u128(offset, interval_u128, rounding)?;
        let quantized = u128::from(origin)
            .checked_add(index.checked_mul(interval_u128).ok_or_else(|| {
                NudgeSpecError::ArithmeticOverflow {
                    context: String::from("网格量化乘算"),
                }
            })?)
            .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                context: String::from("网格量化加法"),
            })?;
        u64::try_from(quantized).map_err(|_| NudgeSpecError::ArithmeticOverflow {
            context: String::from("网格量化结果超出 u64 范围"),
        })
    } else {
        let offset = u128::from(origin - position);
        let inverse_rounding = match rounding {
            RoundingMode::Nearest => RoundingMode::Nearest,
            RoundingMode::Floor => RoundingMode::Ceil,
            RoundingMode::Ceil => RoundingMode::Floor,
        };
        let index = div_round_u128(offset, interval_u128, inverse_rounding)?;
        let back =
            index
                .checked_mul(interval_u128)
                .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
                    context: String::from("网格原点前置量化乘算"),
                })?;
        let quantized = u128::from(origin).saturating_sub(back);
        u64::try_from(quantized).map_err(|_| NudgeSpecError::ArithmeticOverflow {
            context: String::from("网格原点前置量化结果超出 u64 范围"),
        })
    }
}

pub fn compute_nudge_target(
    original_pos: u64,
    direction: NudgeDirection,
    step_samples: u64,
    grid: &GridSpec,
    rounding: RoundingMode,
    boundary: BoundaryPolicy,
    clip_id: &str,
) -> Result<(u64, bool, bool), NudgeSpecError> {
    let signed_delta = direction.sign() * i128::from(step_samples);
    let candidate = i128::from(original_pos)
        .checked_add(signed_delta)
        .ok_or_else(|| NudgeSpecError::ArithmeticOverflow {
            context: format!("片段 {} 位置偏移", clip_id),
        })?;

    if candidate < 0 {
        return match boundary {
            BoundaryPolicy::RejectNegative => Err(NudgeSpecError::NegativePositionNotAllowed {
                clip_id: clip_id.to_owned(),
            }),
            BoundaryPolicy::ClampToZero => Ok((0, false, true)),
        };
    }

    let (snapped_pos, snapped) = grid.snap_position(original_pos, candidate, rounding)?;
    Ok((snapped_pos, snapped, false))
}

fn nominal_frames_per_second(rate: TimecodeRate) -> Result<u128, NudgeSpecError> {
    match rate {
        TimecodeRate::Fps24 => Ok(24),
        TimecodeRate::Fps25 => Ok(25),
        TimecodeRate::Fps29_97NonDrop | TimecodeRate::Fps29_97Drop | TimecodeRate::Fps30 => Ok(30),
        TimecodeRate::Fps50 => Ok(50),
        TimecodeRate::Fps59_94 | TimecodeRate::Fps60 => Ok(60),
        TimecodeRate::Custom {
            numerator,
            denominator,
        } => {
            if numerator == 0 || denominator == 0 {
                return Err(NudgeSpecError::InvalidTimecodeRate);
            }
            div_round_u128(
                u128::from(numerator),
                u128::from(denominator),
                RoundingMode::Nearest,
            )
        }
    }
}

#[cfg(test)]
mod tests;
