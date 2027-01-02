use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PunchPolicyError {
    InvalidRange { detail: String },
    InvalidMeter { detail: String },
    InvalidTempo { detail: String },
    InvalidPreRoll { detail: String },
    InvalidCountIn { detail: String },
    InvalidLoopConfig { detail: String },
    InvalidTrackState { detail: String },
    PolicyConflict { detail: String },
    TimelineOutOfBounds { detail: String },
}

impl fmt::Display for PunchPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { detail } => write!(f, "无效时间区间：{}", detail),
            Self::InvalidMeter { detail } => write!(f, "无效拍号或精度：{}", detail),
            Self::InvalidTempo { detail } => write!(f, "无效速度配置：{}", detail),
            Self::InvalidPreRoll { detail } => write!(f, "无效预卷配置：{}", detail),
            Self::InvalidCountIn { detail } => write!(f, "无效预备拍配置：{}", detail),
            Self::InvalidLoopConfig { detail } => write!(f, "无效循环覆盖配置：{}", detail),
            Self::InvalidTrackState { detail } => write!(f, "无效轨道状态：{}", detail),
            Self::PolicyConflict { detail } => write!(f, "策略冲突：{}", detail),
            Self::TimelineOutOfBounds { detail } => write!(f, "时间轴越界：{}", detail),
        }
    }
}

impl Error for PunchPolicyError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn validate(&self, ppq: u32) -> Result<(), PunchPolicyError> {
        if ppq == 0 || ppq > 96_000 {
            return Err(PunchPolicyError::InvalidMeter {
                detail: format!("每四分音符 tick 数必须在 1..=96000 之间，当前为 {}", ppq),
            });
        }
        if self.numerator == 0 || self.numerator > 32 {
            return Err(PunchPolicyError::InvalidMeter {
                detail: format!("拍号分子必须在 1..=32 之间，当前为 {}", self.numerator),
            });
        }
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_denom {
            return Err(PunchPolicyError::InvalidMeter {
                detail: format!(
                    "拍号分母必须为 1、2、4、8、16 或 32，当前为 {}",
                    self.denominator
                ),
            });
        }
        Ok(())
    }

    pub fn ticks_per_beat(&self, ppq: u32) -> Result<u64, PunchPolicyError> {
        self.validate(ppq)?;
        let numerator = u64::from(ppq) * 4;
        let denom = u64::from(self.denominator);
        if numerator % denom != 0 {
            return Err(PunchPolicyError::InvalidMeter {
                detail: format!(
                    "精度 {} 无法被分母 {} 整除，无法形成精确拍长",
                    ppq, self.denominator
                ),
            });
        }
        Ok(numerator / denom)
    }

    pub fn ticks_per_bar(&self, ppq: u32) -> Result<u64, PunchPolicyError> {
        let beat_ticks = self.ticks_per_beat(ppq)?;
        Ok(beat_ticks.saturating_mul(u64::from(self.numerator)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimelineSpan {
    pub start_tick: u64,
    pub end_tick: u64,
}

impl TimelineSpan {
    pub fn new(start_tick: u64, end_tick: u64) -> Result<Self, PunchPolicyError> {
        if end_tick <= start_tick {
            return Err(PunchPolicyError::InvalidRange {
                detail: format!("结束位置 {} 必须严格大于起始位置 {}", end_tick, start_tick),
            });
        }
        Ok(Self {
            start_tick,
            end_tick,
        })
    }

    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.start_tick < other.end_tick && other.start_tick < self.end_tick
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CountInMode {
    Disabled,
    RecordOnly,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CountInUnit {
    Bars,
    Beats,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PreRollMode {
    Disabled,
    FixedBars,
    AutoLeadIn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverwritePolicy {
    CreateNewTakeLane,
    ReplaceWithinPunch,
    KeepOldAndMute,
    CrossfadeBoundary,
    RejectIfLocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LoopBoundaryAction {
    StopAfterSinglePass,
    ContinueNextTake,
    AutoDisarmAfterPass,
    ExtendPunchWindow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PunchPhase {
    Idle,
    CountIn,
    PreRoll,
    Recording,
    PostRoll,
    Completed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackLockState {
    Unlocked,
    SoftProtected,
    HardLocked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreRollConfig {
    pub mode: PreRollMode,
    pub bars: u16,
    pub min_lead_in_ticks: u64,
    pub max_bars: u16,
}

impl PreRollConfig {
    pub fn disabled() -> Self {
        Self {
            mode: PreRollMode::Disabled,
            bars: 0,
            min_lead_in_ticks: 0,
            max_bars: 16,
        }
    }

    pub fn fixed_bars(bars: u16) -> Self {
        Self {
            mode: PreRollMode::FixedBars,
            bars,
            min_lead_in_ticks: 0,
            max_bars: 16,
        }
    }

    pub fn validate(&self) -> Result<(), PunchPolicyError> {
        if self.max_bars == 0 || self.max_bars > 64 {
            return Err(PunchPolicyError::InvalidPreRoll {
                detail: format!("最大预卷小节数必须在 1..=64 之间，当前为 {}", self.max_bars),
            });
        }
        match self.mode {
            PreRollMode::Disabled => {
                if self.bars != 0 {
                    return Err(PunchPolicyError::InvalidPreRoll {
                        detail: "预卷已禁用时，预卷小节数必须为 0".to_string(),
                    });
                }
            }
            PreRollMode::FixedBars => {
                if self.bars == 0 || self.bars > self.max_bars {
                    return Err(PunchPolicyError::InvalidPreRoll {
                        detail: format!(
                            "固定预卷小节数必须在 1..={} 之间，当前为 {}",
                            self.max_bars, self.bars
                        ),
                    });
                }
            }
            PreRollMode::AutoLeadIn => {
                if self.bars > self.max_bars {
                    return Err(PunchPolicyError::InvalidPreRoll {
                        detail: format!(
                            "自动预卷上限小节数 {} 超过最大值 {}",
                            self.bars, self.max_bars
                        ),
                    });
                }
                if self.min_lead_in_ticks == 0 && self.bars == 0 {
                    return Err(PunchPolicyError::InvalidPreRoll {
                        detail: "自动预卷模式下最小前导 tick 或目标小节数至少有一项大于 0"
                            .to_string(),
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountInConfig {
    pub mode: CountInMode,
    pub unit: CountInUnit,
    pub amount: u16,
    pub accent_downbeat: bool,
    pub click_gain_permille: u16,
    pub silent_visual_only: bool,
}

impl CountInConfig {
    pub fn record_bars(bars: u16) -> Self {
        Self {
            mode: CountInMode::RecordOnly,
            unit: CountInUnit::Bars,
            amount: bars,
            accent_downbeat: true,
            click_gain_permille: 800,
            silent_visual_only: false,
        }
    }

    pub fn validate(&self) -> Result<(), PunchPolicyError> {
        if self.click_gain_permille > 1_000 {
            return Err(PunchPolicyError::InvalidCountIn {
                detail: format!(
                    "节拍器音量千分比必须在 0..=1000 之间，当前为 {}",
                    self.click_gain_permille
                ),
            });
        }
        match self.mode {
            CountInMode::Disabled => {
                if self.amount != 0 {
                    return Err(PunchPolicyError::InvalidCountIn {
                        detail: "预备拍已禁用时，数量必须为 0".to_string(),
                    });
                }
            }
            CountInMode::RecordOnly | CountInMode::Always => {
                let limit = match self.unit {
                    CountInUnit::Bars => 16,
                    CountInUnit::Beats => 64,
                };
                if self.amount == 0 || self.amount > limit {
                    return Err(PunchPolicyError::InvalidCountIn {
                        detail: format!(
                            "预备拍数量必须在 1..={} 之间，当前为 {}",
                            limit, self.amount
                        ),
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopOverwriteConfig {
    pub cycle_enabled: bool,
    pub cycle_span: Option<TimelineSpan>,
    pub overwrite_policy: OverwritePolicy,
    pub boundary_action: LoopBoundaryAction,
    pub max_takes: u16,
    pub crossfade_ticks: u64,
    pub min_take_ticks: u64,
}

impl LoopOverwriteConfig {
    pub fn single_take_lane(punch_duration_ticks: u64) -> Self {
        Self {
            cycle_enabled: false,
            cycle_span: None,
            overwrite_policy: OverwritePolicy::CreateNewTakeLane,
            boundary_action: LoopBoundaryAction::StopAfterSinglePass,
            max_takes: 1,
            crossfade_ticks: 0,
            min_take_ticks: punch_duration_ticks.min(120),
        }
    }

    pub fn validate(&self, punch_span: &TimelineSpan) -> Result<(), PunchPolicyError> {
        if self.max_takes == 0 || self.max_takes > 512 {
            return Err(PunchPolicyError::InvalidLoopConfig {
                detail: format!("最大录音遍数必须在 1..=512 之间，当前为 {}", self.max_takes),
            });
        }
        if self.min_take_ticks > punch_span.duration_ticks() {
            return Err(PunchPolicyError::InvalidLoopConfig {
                detail: format!(
                    "最小有效录音长度 {} 超过穿插区间长度 {}",
                    self.min_take_ticks,
                    punch_span.duration_ticks()
                ),
            });
        }
        if self.overwrite_policy == OverwritePolicy::CrossfadeBoundary {
            if self.crossfade_ticks == 0 {
                return Err(PunchPolicyError::InvalidLoopConfig {
                    detail: "边界交叉淡化策略下淡化长度必须大于 0".to_string(),
                });
            }
            if self.crossfade_ticks.saturating_mul(2) > punch_span.duration_ticks() {
                return Err(PunchPolicyError::InvalidLoopConfig {
                    detail: "双向交叉淡化总长度超过穿插区间长度".to_string(),
                });
            }
        }
        if self.cycle_enabled {
            let span = match self.cycle_span {
                Some(s) => s,
                None => {
                    return Err(PunchPolicyError::InvalidLoopConfig {
                        detail: "启用自动循环时必须指定循环区间".to_string(),
                    });
                }
            };
            if span.start_tick > punch_span.start_tick || span.end_tick < punch_span.end_tick {
                return Err(PunchPolicyError::InvalidLoopConfig {
                    detail: "循环区间必须完整包含穿插录音区间".to_string(),
                });
            }
        } else if self.boundary_action == LoopBoundaryAction::ContinueNextTake {
            return Err(PunchPolicyError::InvalidLoopConfig {
                detail: "未启用循环时边界动作不能为继续下一遍".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountInCue {
    pub index: u16,
    pub offset_ticks_before_start: u64,
    pub is_downbeat: bool,
    pub audible: bool,
    pub gain_permille: u16,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPunchSchedule {
    pub transport_start_tick: u64,
    pub pre_roll_span: Option<TimelineSpan>,
    pub punch_span: TimelineSpan,
    pub post_roll_span: Option<TimelineSpan>,
    pub total_window_span: TimelineSpan,
    pub effective_pre_roll_bars: u16,
    pub pre_roll_clamped_to_zero: bool,
    pub count_in_cues: Vec<CountInCue>,
    pub count_in_total_ticks: u64,
    pub count_in_total_ms: u64,
    pub cycle_span: Option<TimelineSpan>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverwriteDecision {
    pub track_id: String,
    pub policy_applied: OverwritePolicy,
    pub take_number: u16,
    pub allow_record: bool,
    pub replace_existing: bool,
    pub create_take_lane: bool,
    pub crossfade_in_ticks: u64,
    pub crossfade_out_ticks: u64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassOutcome {
    pub completed_pass: u16,
    pub next_phase: PunchPhase,
    pub next_take_number: Option<u16>,
    pub keep_armed: bool,
    pub next_transport_tick: u64,
    pub decision_summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyAuditReport {
    pub spec_valid: bool,
    pub total_tracks: usize,
    pub hard_locked_tracks: BTreeSet<String>,
    pub soft_protected_tracks: BTreeSet<String>,
    pub protected_range_overlaps: Vec<(u64, u64)>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PunchPrerollCountInSpec {
    pub ppq: u32,
    pub tempo_bpm_milli: u32,
    pub time_signature: TimeSignature,
    pub punch_span: TimelineSpan,
    pub post_roll_bars: u16,
    pub pre_roll: PreRollConfig,
    pub count_in: CountInConfig,
    pub loop_overwrite: LoopOverwriteConfig,
    pub track_locks: BTreeMap<String, TrackLockState>,
    pub protected_ranges: BTreeSet<(u64, u64)>,
}

impl PunchPrerollCountInSpec {
    pub fn new(
        ppq: u32,
        tempo_bpm_milli: u32,
        time_signature: TimeSignature,
        punch_span: TimelineSpan,
        pre_roll: PreRollConfig,
        count_in: CountInConfig,
        loop_overwrite: LoopOverwriteConfig,
    ) -> Self {
        Self {
            ppq,
            tempo_bpm_milli,
            time_signature,
            punch_span,
            post_roll_bars: 0,
            pre_roll,
            count_in,
            loop_overwrite,
            track_locks: BTreeMap::new(),
            protected_ranges: BTreeSet::new(),
        }
    }

    pub fn set_track_lock(&mut self, track_id: impl Into<String>, state: TrackLockState) {
        self.track_locks.insert(track_id.into(), state);
    }

    pub fn add_protected_range(&mut self, span: TimelineSpan) {
        self.protected_ranges
            .insert((span.start_tick, span.end_tick));
    }

    pub fn validate(&self) -> Result<(), PunchPolicyError> {
        self.time_signature.validate(self.ppq)?;
        let _ = self.time_signature.ticks_per_bar(self.ppq)?;
        if self.tempo_bpm_milli < 20_000 || self.tempo_bpm_milli > 400_000 {
            return Err(PunchPolicyError::InvalidTempo {
                detail: format!(
                    "速度必须在 20.000..=400.000 BPM 之间，当前毫 BPM 为 {}",
                    self.tempo_bpm_milli
                ),
            });
        }
        if self.post_roll_bars > 64 {
            return Err(PunchPolicyError::InvalidRange {
                detail: format!(
                    "后卷小节数必须在 0..=64 之间，当前为 {}",
                    self.post_roll_bars
                ),
            });
        }
        self.pre_roll.validate()?;
        self.count_in.validate()?;
        self.loop_overwrite.validate(&self.punch_span)?;
        for (start, end) in &self.protected_ranges {
            if *end <= *start {
                return Err(PunchPolicyError::InvalidRange {
                    detail: format!("受保护区间 [{}, {}) 非法", start, end),
                });
            }
        }
        Ok(())
    }

    fn ticks_to_ms(&self, ticks: u64) -> u64 {
        let numerator = u128::from(ticks) * 60_000_000_u128;
        let denominator = u128::from(self.ppq) * u128::from(self.tempo_bpm_milli);
        if denominator == 0 {
            return 0;
        }
        let rounded = (numerator + denominator / 2) / denominator;
        u64::try_from(rounded).unwrap_or_max()
    }

    pub fn resolve_schedule(
        &self,
        is_recording: bool,
    ) -> Result<ResolvedPunchSchedule, PunchPolicyError> {
        self.validate()?;
        let bar_ticks = self.time_signature.ticks_per_bar(self.ppq)?;
        let beat_ticks = self.time_signature.ticks_per_beat(self.ppq)?;

        let desired_pre_roll_ticks = match self.pre_roll.mode {
            PreRollMode::Disabled => 0,
            PreRollMode::FixedBars => bar_ticks.saturating_mul(u64::from(self.pre_roll.bars)),
            PreRollMode::AutoLeadIn => {
                let by_bars = if self.pre_roll.bars == 0 {
                    0
                } else {
                    bar_ticks.saturating_mul(u64::from(self.pre_roll.bars))
                };
                let needed = by_bars.max(self.pre_roll.min_lead_in_ticks);
                let aligned_bars = needed
                    .div_ceil(bar_ticks)
                    .min(u64::from(self.pre_roll.max_bars));
                aligned_bars.saturating_mul(bar_ticks)
            }
        };

        let (transport_start_tick, pre_roll_clamped_to_zero) =
            if desired_pre_roll_ticks > self.punch_span.start_tick {
                (0, true)
            } else {
                (self.punch_span.start_tick - desired_pre_roll_ticks, false)
            };

        let actual_pre_roll_ticks = self
            .punch_span
            .start_tick
            .saturating_sub(transport_start_tick);
        let effective_pre_roll_bars =
            u16::try_from(actual_pre_roll_ticks / bar_ticks).unwrap_or_max();

        let pre_roll_span = if actual_pre_roll_ticks > 0 {
            Some(TimelineSpan::new(
                transport_start_tick,
                self.punch_span.start_tick,
            )?)
        } else {
            None
        };

        let post_roll_ticks = bar_ticks.saturating_mul(u64::from(self.post_roll_bars));
        let post_roll_end = self.punch_span.end_tick.saturating_add(post_roll_ticks);
        let post_roll_span = if post_roll_ticks > 0 {
            Some(TimelineSpan::new(self.punch_span.end_tick, post_roll_end)?)
        } else {
            None
        };

        let total_window_span = TimelineSpan::new(transport_start_tick, post_roll_end)?;

        let count_in_active = match self.count_in.mode {
            CountInMode::Disabled => false,
            CountInMode::RecordOnly => is_recording,
            CountInMode::Always => true,
        };

        let mut count_in_cues = Vec::new();
        let mut count_in_total_ticks = 0_u64;
        if count_in_active {
            let total_beats_u64 = match self.count_in.unit {
                CountInUnit::Bars => {
                    u64::from(self.count_in.amount) * u64::from(self.time_signature.numerator)
                }
                CountInUnit::Beats => u64::from(self.count_in.amount),
            };
            let total_beats =
                u16::try_from(total_beats_u64).map_err(|_| PunchPolicyError::InvalidCountIn {
                    detail: "预备拍总拍数超出 u16 范围".to_string(),
                })?;
            count_in_total_ticks = total_beats_u64.saturating_mul(beat_ticks);
            let beats_per_bar = u16::from(self.time_signature.numerator);
            for i in 0..total_beats {
                let is_downbeat = beats_per_bar > 0 && (i % beats_per_bar == 0);
                let gain = if self.count_in.silent_visual_only {
                    0
                } else if is_downbeat && self.count_in.accent_downbeat {
                    self.count_in.click_gain_permille
                } else {
                    self.count_in.click_gain_permille.saturating_mul(3) / 4
                };
                let offset = u64::from(total_beats - i).saturating_mul(beat_ticks);
                count_in_cues.push(CountInCue {
                    index: i,
                    offset_ticks_before_start: offset,
                    is_downbeat,
                    audible: !self.count_in.silent_visual_only,
                    gain_permille: gain,
                    duration_ms: self.ticks_to_ms(beat_ticks),
                });
            }
        }

        let count_in_total_ms = self.ticks_to_ms(count_in_total_ticks);

        Ok(ResolvedPunchSchedule {
            transport_start_tick,
            pre_roll_span,
            punch_span: self.punch_span,
            post_roll_span,
            total_window_span,
            effective_pre_roll_bars,
            pre_roll_clamped_to_zero,
            count_in_cues,
            count_in_total_ticks,
            count_in_total_ms,
            cycle_span: self.loop_overwrite.cycle_span,
        })
    }

    pub fn phase_at_tick(
        &self,
        tick: u64,
        is_recording: bool,
        count_in_remaining_ticks: u64,
    ) -> Result<PunchPhase, PunchPolicyError> {
        let schedule = self.resolve_schedule(is_recording)?;
        if count_in_remaining_ticks > 0 {
            return Ok(PunchPhase::CountIn);
        }
        if tick < schedule.transport_start_tick {
            return Ok(PunchPhase::Idle);
        }
        if let Some(pre) = schedule.pre_roll_span
            && pre.contains_tick(tick)
        {
            return Ok(PunchPhase::PreRoll);
        }
        if schedule.punch_span.contains_tick(tick) {
            return Ok(if is_recording {
                PunchPhase::Recording
            } else {
                PunchPhase::PreRoll
            });
        }
        if let Some(post) = schedule.post_roll_span
            && post.contains_tick(tick)
        {
            return Ok(PunchPhase::PostRoll);
        }
        Ok(PunchPhase::Completed)
    }

    pub fn evaluate_overwrite(
        &self,
        track_id: &str,
        completed_takes: u16,
        has_existing_clip: bool,
    ) -> Result<OverwriteDecision, PunchPolicyError> {
        self.validate()?;
        if track_id.trim().is_empty() {
            return Err(PunchPolicyError::InvalidTrackState {
                detail: "轨道标识不能为空".to_string(),
            });
        }
        let lock_state = match self.track_locks.get(track_id) {
            Some(state) => *state,
            None => TrackLockState::Unlocked,
        };
        if lock_state == TrackLockState::HardLocked {
            return Ok(OverwriteDecision {
                track_id: track_id.to_string(),
                policy_applied: self.loop_overwrite.overwrite_policy,
                take_number: completed_takes,
                allow_record: false,
                replace_existing: false,
                create_take_lane: false,
                crossfade_in_ticks: 0,
                crossfade_out_ticks: 0,
                reason: "轨道已硬锁定，禁止穿插覆盖写入".to_string(),
            });
        }
        if completed_takes >= self.loop_overwrite.max_takes {
            return Ok(OverwriteDecision {
                track_id: track_id.to_string(),
                policy_applied: self.loop_overwrite.overwrite_policy,
                take_number: completed_takes,
                allow_record: false,
                replace_existing: false,
                create_take_lane: false,
                crossfade_in_ticks: 0,
                crossfade_out_ticks: 0,
                reason: format!(
                    "已达到最大录音遍数上限 {}，停止新增覆盖",
                    self.loop_overwrite.max_takes
                ),
            });
        }
        let next_take = completed_takes.saturating_add(1);
        match self.loop_overwrite.overwrite_policy {
            OverwritePolicy::CreateNewTakeLane => Ok(OverwriteDecision {
                track_id: track_id.to_string(),
                policy_applied: OverwritePolicy::CreateNewTakeLane,
                take_number: next_take,
                allow_record: true,
                replace_existing: false,
                create_take_lane: true,
                crossfade_in_ticks: 0,
                crossfade_out_ticks: 0,
                reason: "新建独立 Take 泳道保留历史录音".to_string(),
            }),
            OverwritePolicy::ReplaceWithinPunch => {
                if lock_state == TrackLockState::SoftProtected && has_existing_clip {
                    return Ok(OverwriteDecision {
                        track_id: track_id.to_string(),
                        policy_applied: OverwritePolicy::CreateNewTakeLane,
                        take_number: next_take,
                        allow_record: true,
                        replace_existing: false,
                        create_take_lane: true,
                        crossfade_in_ticks: 0,
                        crossfade_out_ticks: 0,
                        reason: "轨道处于软保护状态，已自动回退为新建 Take 泳道".to_string(),
                    });
                }
                Ok(OverwriteDecision {
                    track_id: track_id.to_string(),
                    policy_applied: OverwritePolicy::ReplaceWithinPunch,
                    take_number: next_take,
                    allow_record: true,
                    replace_existing: has_existing_clip,
                    create_take_lane: false,
                    crossfade_in_ticks: 0,
                    crossfade_out_ticks: 0,
                    reason: "在穿插区间内原地替换现有素材".to_string(),
                })
            }
            OverwritePolicy::KeepOldAndMute => Ok(OverwriteDecision {
                track_id: track_id.to_string(),
                policy_applied: OverwritePolicy::KeepOldAndMute,
                take_number: next_take,
                allow_record: true,
                replace_existing: false,
                create_take_lane: true,
                crossfade_in_ticks: 0,
                crossfade_out_ticks: 0,
                reason: "保留旧素材并静音，新 Take 设为当前激活版本".to_string(),
            }),
            OverwritePolicy::CrossfadeBoundary => Ok(OverwriteDecision {
                track_id: track_id.to_string(),
                policy_applied: OverwritePolicy::CrossfadeBoundary,
                take_number: next_take,
                allow_record: true,
                replace_existing: has_existing_clip,
                create_take_lane: lock_state == TrackLockState::SoftProtected,
                crossfade_in_ticks: self.loop_overwrite.crossfade_ticks,
                crossfade_out_ticks: self.loop_overwrite.crossfade_ticks,
                reason: "穿插边界应用对称交叉淡化防止爆音".to_string(),
            }),
            OverwritePolicy::RejectIfLocked => {
                if lock_state != TrackLockState::Unlocked {
                    return Ok(OverwriteDecision {
                        track_id: track_id.to_string(),
                        policy_applied: OverwritePolicy::RejectIfLocked,
                        take_number: completed_takes,
                        allow_record: false,
                        replace_existing: false,
                        create_take_lane: false,
                        crossfade_in_ticks: 0,
                        crossfade_out_ticks: 0,
                        reason: "轨道存在保护或锁定标记，按策略拒绝写入".to_string(),
                    });
                }
                Ok(OverwriteDecision {
                    track_id: track_id.to_string(),
                    policy_applied: OverwritePolicy::RejectIfLocked,
                    take_number: next_take,
                    allow_record: true,
                    replace_existing: has_existing_clip,
                    create_take_lane: false,
                    crossfade_in_ticks: 0,
                    crossfade_out_ticks: 0,
                    reason: "轨道未锁定，允许执行穿插写入".to_string(),
                })
            }
        }
    }

    pub fn advance_after_loop_pass(
        &self,
        current_pass: u16,
        is_recording: bool,
    ) -> Result<PassOutcome, PunchPolicyError> {
        let schedule = self.resolve_schedule(is_recording)?;
        if current_pass == 0 {
            return Err(PunchPolicyError::InvalidLoopConfig {
                detail: "当前录音遍数必须从 1 开始计数".to_string(),
            });
        }
        let loop_start = match schedule.cycle_span {
            Some(span) => span.start_tick,
            None => schedule.transport_start_tick,
        };
        if !self.loop_overwrite.cycle_enabled || current_pass >= self.loop_overwrite.max_takes {
            return Ok(PassOutcome {
                completed_pass: current_pass,
                next_phase: PunchPhase::Completed,
                next_take_number: None,
                keep_armed: false,
                next_transport_tick: schedule.punch_span.end_tick,
                decision_summary: "已完成最后一遍或循环已关闭，自动结束录音".to_string(),
            });
        }
        match self.loop_overwrite.boundary_action {
            LoopBoundaryAction::StopAfterSinglePass => Ok(PassOutcome {
                completed_pass: current_pass,
                next_phase: PunchPhase::Completed,
                next_take_number: None,
                keep_armed: false,
                next_transport_tick: schedule.punch_span.end_tick,
                decision_summary: "单遍完成后自动停止传输".to_string(),
            }),
            LoopBoundaryAction::ContinueNextTake => Ok(PassOutcome {
                completed_pass: current_pass,
                next_phase: PunchPhase::PreRoll,
                next_take_number: Some(current_pass.saturating_add(1)),
                keep_armed: true,
                next_transport_tick: loop_start,
                decision_summary: "循环回绕至起点并继续录制下一遍 Take".to_string(),
            }),
            LoopBoundaryAction::AutoDisarmAfterPass => Ok(PassOutcome {
                completed_pass: current_pass,
                next_phase: PunchPhase::PreRoll,
                next_take_number: None,
                keep_armed: false,
                next_transport_tick: loop_start,
                decision_summary: "当前遍完成后自动解除录音武装并进入监听回放".to_string(),
            }),
            LoopBoundaryAction::ExtendPunchWindow => Ok(PassOutcome {
                completed_pass: current_pass,
                next_phase: PunchPhase::Recording,
                next_take_number: Some(current_pass.saturating_add(1)),
                keep_armed: true,
                next_transport_tick: schedule.punch_span.end_tick,
                decision_summary: "保持武装状态并顺延穿插结束窗口".to_string(),
            }),
        }
    }

    pub fn audit(&self) -> Result<PolicyAuditReport, PunchPolicyError> {
        self.validate()?;
        let mut hard_locked_tracks = BTreeSet::new();
        let mut soft_protected_tracks = BTreeSet::new();
        for (track_id, state) in &self.track_locks {
            match state {
                TrackLockState::HardLocked => {
                    hard_locked_tracks.insert(track_id.clone());
                }
                TrackLockState::SoftProtected => {
                    soft_protected_tracks.insert(track_id.clone());
                }
                TrackLockState::Unlocked => {}
            }
        }
        let mut protected_range_overlaps = Vec::new();
        for (start, end) in &self.protected_ranges {
            let span = TimelineSpan::new(*start, *end)?;
            if span.overlaps(&self.punch_span) {
                protected_range_overlaps.push((*start, *end));
            }
        }
        let mut warnings = Vec::new();
        let schedule = self.resolve_schedule(true)?;
        if schedule.pre_roll_clamped_to_zero {
            warnings.push("预卷起点早于时间轴零点，已自动钳位至 0 tick".to_string());
        }
        if !protected_range_overlaps.is_empty() {
            warnings.push("穿插录音区间与受保护时间范围存在重叠".to_string());
        }
        if !hard_locked_tracks.is_empty() {
            warnings.push("存在硬锁定轨道，穿插录音时将拒绝写入这些轨道".to_string());
        }
        Ok(PolicyAuditReport {
            spec_valid: true,
            total_tracks: self.track_locks.len(),
            hard_locked_tracks,
            soft_protected_tracks,
            protected_range_overlaps,
            warnings,
        })
    }
}

trait U16SaturateExt {
    fn unwrap_or_max(self) -> u16;
}

impl U16SaturateExt for Result<u16, core::num::TryFromIntError> {
    fn unwrap_or_max(self) -> u16 {
        match self {
            Ok(v) => v,
            Err(_) => u16::MAX,
        }
    }
}

trait U64SaturateExt {
    fn unwrap_or_max(self) -> u64;
}

impl U64SaturateExt for Result<u64, core::num::TryFromIntError> {
    fn unwrap_or_max(self) -> u64 {
        match self {
            Ok(v) => v,
            Err(_) => u64::MAX,
        }
    }
}

#[cfg(test)]
mod tests;
