use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantizationGrid {
    None,
    Bar8,
    Bar4,
    Bar2,
    Bar1,
    Half,
    Quarter,
    Eighth,
    EighthTriplet,
    Sixteenth,
    SixteenthTriplet,
    ThirtySecond,
}

impl QuantizationGrid {
    pub fn is_immediate(self) -> bool {
        matches!(self, Self::None)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "即时直通",
            Self::Bar8 => "8小节",
            Self::Bar4 => "4小节",
            Self::Bar2 => "2小节",
            Self::Bar1 => "1小节",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
        }
    }

    pub fn ticks_for_signature(self, sig: TimeSignature) -> Result<u64, LaunchQuantizeError> {
        sig.validate()?;
        let ppq = u64::from(sig.ppq);
        let bar_ticks = sig.bar_ticks()?;
        let ticks = match self {
            Self::None => 0,
            Self::Bar8 => bar_ticks
                .checked_mul(8)
                .ok_or(LaunchQuantizeError::TickOverflow)?,
            Self::Bar4 => bar_ticks
                .checked_mul(4)
                .ok_or(LaunchQuantizeError::TickOverflow)?,
            Self::Bar2 => bar_ticks
                .checked_mul(2)
                .ok_or(LaunchQuantizeError::TickOverflow)?,
            Self::Bar1 => bar_ticks,
            Self::Half => ppq
                .checked_mul(2)
                .ok_or(LaunchQuantizeError::TickOverflow)?,
            Self::Quarter => ppq,
            Self::Eighth => {
                if ppq % 2 != 0 {
                    return Err(LaunchQuantizeError::UnsupportedGridDivisor {
                        ppq: sig.ppq,
                        grid_zh: self.label_zh(),
                    });
                }
                ppq / 2
            }
            Self::EighthTriplet => {
                if ppq % 3 != 0 {
                    return Err(LaunchQuantizeError::UnsupportedGridDivisor {
                        ppq: sig.ppq,
                        grid_zh: self.label_zh(),
                    });
                }
                ppq / 3
            }
            Self::Sixteenth => {
                if ppq % 4 != 0 {
                    return Err(LaunchQuantizeError::UnsupportedGridDivisor {
                        ppq: sig.ppq,
                        grid_zh: self.label_zh(),
                    });
                }
                ppq / 4
            }
            Self::SixteenthTriplet => {
                if ppq % 6 != 0 {
                    return Err(LaunchQuantizeError::UnsupportedGridDivisor {
                        ppq: sig.ppq,
                        grid_zh: self.label_zh(),
                    });
                }
                ppq / 6
            }
            Self::ThirtySecond => {
                if ppq % 8 != 0 {
                    return Err(LaunchQuantizeError::UnsupportedGridDivisor {
                        ppq: sig.ppq,
                        grid_zh: self.label_zh(),
                    });
                }
                ppq / 8
            }
        };
        Ok(ticks)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GlobalOverrideMode {
    FollowHierarchy,
    OverrideAllExceptImmediate,
    ForceGlobalGrid,
    ForceImmediateBypass,
    OverrideOnlyUnsetClips,
}

impl GlobalOverrideMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FollowHierarchy => "遵循层级优先级",
            Self::OverrideAllExceptImmediate => "全局覆盖并保留即时直通",
            Self::ForceGlobalGrid => "全局强制统一网格",
            Self::ForceImmediateBypass => "全局即时直通旁路",
            Self::OverrideOnlyUnsetClips => "仅覆盖未设置独立量化的片段",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QuantizeSource {
    GlobalImmediateBypass,
    GlobalForced,
    GlobalOverrideFallback,
    ClipImmediateBypass,
    ClipOverride,
    TrackDefault,
    SceneDefault,
    GlobalDefault,
}

impl QuantizeSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::GlobalImmediateBypass => "全局即时直通",
            Self::GlobalForced => "全局强制覆盖",
            Self::GlobalOverrideFallback => "全局覆盖回退",
            Self::ClipImmediateBypass => "单片段即时直通",
            Self::ClipOverride => "单片段独立量化",
            Self::TrackDefault => "轨道默认量化",
            Self::SceneDefault => "场景默认量化",
            Self::GlobalDefault => "全局默认量化",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
    pub ppq: u32,
}

impl TimeSignature {
    pub fn standard_four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
            ppq: 960,
        }
    }

    pub fn validate(self) -> Result<(), LaunchQuantizeError> {
        if self.numerator == 0 || self.numerator > 32 {
            return Err(LaunchQuantizeError::InvalidNumerator {
                value: self.numerator,
            });
        }
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_denom {
            return Err(LaunchQuantizeError::InvalidDenominator {
                value: self.denominator,
            });
        }
        if self.ppq < 24 || self.ppq > 19200 {
            return Err(LaunchQuantizeError::InvalidPpq { value: self.ppq });
        }
        Ok(())
    }

    pub fn bar_ticks(self) -> Result<u64, LaunchQuantizeError> {
        self.validate()?;
        let numerator_ticks = u64::from(self.ppq)
            .checked_mul(4)
            .and_then(|v| v.checked_mul(u64::from(self.numerator)))
            .ok_or(LaunchQuantizeError::TickOverflow)?;
        let denom = u64::from(self.denominator);
        if numerator_ticks % denom != 0 {
            return Err(LaunchQuantizeError::NonIntegerBarTicks {
                ppq: self.ppq,
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(numerator_ticks / denom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchPolicyConfig {
    pub global_default: QuantizationGrid,
    pub global_override_mode: GlobalOverrideMode,
    pub global_override_grid: Option<QuantizationGrid>,
    pub late_trigger_window_ticks: u64,
    pub snap_exact_boundary_now: bool,
    pub max_pending_entries: usize,
}

impl LaunchPolicyConfig {
    pub fn default_policy() -> Self {
        Self {
            global_default: QuantizationGrid::Bar1,
            global_override_mode: GlobalOverrideMode::FollowHierarchy,
            global_override_grid: None,
            late_trigger_window_ticks: 0,
            snap_exact_boundary_now: true,
            max_pending_entries: 4096,
        }
    }

    pub fn validate(&self) -> Result<(), LaunchQuantizeError> {
        if self.max_pending_entries == 0 || self.max_pending_entries > 65536 {
            return Err(LaunchQuantizeError::InvalidPendingCapacity {
                value: self.max_pending_entries,
            });
        }
        match self.global_override_mode {
            GlobalOverrideMode::OverrideAllExceptImmediate
            | GlobalOverrideMode::ForceGlobalGrid => {
                if self.global_override_grid.is_none() {
                    return Err(LaunchQuantizeError::MissingGlobalOverrideGrid {
                        mode_zh: self.global_override_mode.label_zh(),
                    });
                }
            }
            GlobalOverrideMode::FollowHierarchy
            | GlobalOverrideMode::ForceImmediateBypass
            | GlobalOverrideMode::OverrideOnlyUnsetClips => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipQuantizeConfig {
    pub clip_id: u64,
    pub track_id: u32,
    pub scene_id: u32,
    pub override_grid: Option<QuantizationGrid>,
    pub allow_immediate_bypass: bool,
    pub lock_clip_priority: bool,
}

impl ClipQuantizeConfig {
    pub fn new(clip_id: u64, track_id: u32, scene_id: u32) -> Self {
        Self {
            clip_id,
            track_id,
            scene_id,
            override_grid: None,
            allow_immediate_bypass: true,
            lock_clip_priority: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedQuantizeDecision {
    pub clip_id: u64,
    pub effective_grid: QuantizationGrid,
    pub source: QuantizeSource,
    pub grid_ticks: u64,
    pub immediate_bypass: bool,
    pub overridden_by_global: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchSchedulePlan {
    pub clip_id: u64,
    pub request_tick: u64,
    pub scheduled_tick: u64,
    pub wait_ticks: u64,
    pub effective_grid: QuantizationGrid,
    pub source: QuantizeSource,
    pub immediate_bypass: bool,
    pub late_compensated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchScheduleSummary {
    pub plans: Vec<LaunchSchedulePlan>,
    pub immediate_count: usize,
    pub quantized_count: usize,
    pub global_override_count: usize,
    pub max_wait_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuantizeTelemetrySnapshot {
    pub total_clips: usize,
    pub active_immediate_clips: usize,
    pub track_default_count: usize,
    pub scene_default_count: usize,
    pub history_seq: u64,
    pub decision_counts: BTreeMap<QuantizeSource, u64>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchQuantizeError {
    InvalidNumerator {
        value: u8,
    },
    InvalidDenominator {
        value: u8,
    },
    InvalidPpq {
        value: u32,
    },
    NonIntegerBarTicks {
        ppq: u32,
        numerator: u8,
        denominator: u8,
    },
    UnsupportedGridDivisor {
        ppq: u32,
        grid_zh: &'static str,
    },
    InvalidPendingCapacity {
        value: usize,
    },
    MissingGlobalOverrideGrid {
        mode_zh: &'static str,
    },
    DuplicateClipId {
        clip_id: u64,
    },
    ClipNotFound {
        clip_id: u64,
    },
    ClipCapacityExceeded {
        limit: usize,
    },
    ImmediateBypassForbidden {
        clip_id: u64,
    },
    TickOverflow,
    BatchTooLarge {
        count: usize,
        limit: usize,
    },
}

impl fmt::Display for LaunchQuantizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNumerator { value } => {
                write!(f, "拍号分子非法（{value}），必须位于 1 到 32 之间")
            }
            Self::InvalidDenominator { value } => {
                write!(f, "拍号分母非法（{value}），必须为 1、2、4、8、16 或 32")
            }
            Self::InvalidPpq { value } => {
                write!(f, "PPQ 分辨率非法（{value}），必须位于 24 到 19200 之间")
            }
            Self::NonIntegerBarTicks {
                ppq,
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "当前拍号 {numerator}/{denominator} 与 PPQ={ppq} 无法整除生成小节刻数"
                )
            }
            Self::UnsupportedGridDivisor { ppq, grid_zh } => {
                write!(f, "当前 PPQ={ppq} 无法整除量化网格「{grid_zh}」")
            }
            Self::InvalidPendingCapacity { value } => {
                write!(f, "待触发队列容量非法（{value}），必须位于 1 到 65536 之间")
            }
            Self::MissingGlobalOverrideGrid { mode_zh } => {
                write!(f, "模式「{mode_zh}」必须显式指定全局覆盖量化网格")
            }
            Self::DuplicateClipId { clip_id } => {
                write!(f, "片段编号 {clip_id} 已存在，不能重复注册")
            }
            Self::ClipNotFound { clip_id } => {
                write!(f, "未找到编号为 {clip_id} 的片段量化配置")
            }
            Self::ClipCapacityExceeded { limit } => {
                write!(f, "片段配置数量超过上限 {limit}")
            }
            Self::ImmediateBypassForbidden { clip_id } => {
                write!(f, "片段 {clip_id} 已禁用单片段即时直通，无法设置为无量化")
            }
            Self::TickOverflow => write!(f, "量化刻数计算发生整数溢出"),
            Self::BatchTooLarge { count, limit } => {
                write!(f, "批量触发数量（{count}）超过上限 {limit}")
            }
        }
    }
}

impl Error for LaunchQuantizeError {}

#[derive(Debug, Clone)]
pub struct LaunchQuantizeResolver {
    signature: TimeSignature,
    policy: LaunchPolicyConfig,
    track_defaults: BTreeMap<u32, QuantizationGrid>,
    scene_defaults: BTreeMap<u32, QuantizationGrid>,
    clips: BTreeMap<u64, ClipQuantizeConfig>,
    history_seq: u64,
    decision_counts: BTreeMap<QuantizeSource, u64>,
    active_immediate_clips: BTreeSet<u64>,
}

impl LaunchQuantizeResolver {
    pub fn new(
        signature: TimeSignature,
        policy: LaunchPolicyConfig,
    ) -> Result<Self, LaunchQuantizeError> {
        signature.validate()?;
        policy.validate()?;
        let _ = policy.global_default.ticks_for_signature(signature)?;
        if let Some(override_grid) = policy.global_override_grid {
            let _ = override_grid.ticks_for_signature(signature)?;
        }
        Ok(Self {
            signature,
            policy,
            track_defaults: BTreeMap::new(),
            scene_defaults: BTreeMap::new(),
            clips: BTreeMap::new(),
            history_seq: 0,
            decision_counts: BTreeMap::new(),
            active_immediate_clips: BTreeSet::new(),
        })
    }

    pub fn signature(&self) -> TimeSignature {
        self.signature
    }

    pub fn policy(&self) -> LaunchPolicyConfig {
        self.policy
    }

    pub fn set_time_signature(
        &mut self,
        signature: TimeSignature,
    ) -> Result<(), LaunchQuantizeError> {
        signature.validate()?;
        let _ = self.policy.global_default.ticks_for_signature(signature)?;
        if let Some(override_grid) = self.policy.global_override_grid {
            let _ = override_grid.ticks_for_signature(signature)?;
        }
        for grid in self.track_defaults.values() {
            let _ = grid.ticks_for_signature(signature)?;
        }
        for grid in self.scene_defaults.values() {
            let _ = grid.ticks_for_signature(signature)?;
        }
        for clip in self.clips.values() {
            if let Some(grid) = clip.override_grid {
                let _ = grid.ticks_for_signature(signature)?;
            }
        }
        self.signature = signature;
        self.bump_seq();
        Ok(())
    }

    pub fn set_policy(&mut self, policy: LaunchPolicyConfig) -> Result<(), LaunchQuantizeError> {
        policy.validate()?;
        let _ = policy.global_default.ticks_for_signature(self.signature)?;
        if let Some(override_grid) = policy.global_override_grid {
            let _ = override_grid.ticks_for_signature(self.signature)?;
        }
        self.policy = policy;
        self.rebuild_immediate_index();
        self.bump_seq();
        Ok(())
    }

    pub fn set_global_override(
        &mut self,
        mode: GlobalOverrideMode,
        grid: Option<QuantizationGrid>,
    ) -> Result<(), LaunchQuantizeError> {
        let mut next = self.policy;
        next.global_override_mode = mode;
        next.global_override_grid = grid;
        self.set_policy(next)
    }

    pub fn set_track_default(
        &mut self,
        track_id: u32,
        grid: QuantizationGrid,
    ) -> Result<(), LaunchQuantizeError> {
        let _ = grid.ticks_for_signature(self.signature)?;
        self.track_defaults.insert(track_id, grid);
        self.rebuild_immediate_index();
        self.bump_seq();
        Ok(())
    }

    pub fn clear_track_default(&mut self, track_id: u32) -> Option<QuantizationGrid> {
        let removed = self.track_defaults.remove(&track_id);
        if removed.is_some() {
            self.rebuild_immediate_index();
            self.bump_seq();
        }
        removed
    }

    pub fn set_scene_default(
        &mut self,
        scene_id: u32,
        grid: QuantizationGrid,
    ) -> Result<(), LaunchQuantizeError> {
        let _ = grid.ticks_for_signature(self.signature)?;
        self.scene_defaults.insert(scene_id, grid);
        self.rebuild_immediate_index();
        self.bump_seq();
        Ok(())
    }

    pub fn clear_scene_default(&mut self, scene_id: u32) -> Option<QuantizationGrid> {
        let removed = self.scene_defaults.remove(&scene_id);
        if removed.is_some() {
            self.rebuild_immediate_index();
            self.bump_seq();
        }
        removed
    }

    pub fn register_clip(&mut self, config: ClipQuantizeConfig) -> Result<(), LaunchQuantizeError> {
        if self.clips.contains_key(&config.clip_id) {
            return Err(LaunchQuantizeError::DuplicateClipId {
                clip_id: config.clip_id,
            });
        }
        if self.clips.len() >= self.policy.max_pending_entries {
            return Err(LaunchQuantizeError::ClipCapacityExceeded {
                limit: self.policy.max_pending_entries,
            });
        }
        if let Some(grid) = config.override_grid {
            if grid.is_immediate() && !config.allow_immediate_bypass {
                return Err(LaunchQuantizeError::ImmediateBypassForbidden {
                    clip_id: config.clip_id,
                });
            }
            let _ = grid.ticks_for_signature(self.signature)?;
        }
        self.clips.insert(config.clip_id, config);
        self.refresh_clip_immediate(config.clip_id);
        self.bump_seq();
        Ok(())
    }

    pub fn remove_clip(&mut self, clip_id: u64) -> Option<ClipQuantizeConfig> {
        let removed = self.clips.remove(&clip_id);
        if removed.is_some() {
            self.active_immediate_clips.remove(&clip_id);
            self.bump_seq();
        }
        removed
    }

    pub fn set_clip_override(
        &mut self,
        clip_id: u64,
        grid: Option<QuantizationGrid>,
    ) -> Result<(), LaunchQuantizeError> {
        let sig = self.signature;
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(LaunchQuantizeError::ClipNotFound { clip_id })?;
        if let Some(target) = grid {
            if target.is_immediate() && !clip.allow_immediate_bypass {
                return Err(LaunchQuantizeError::ImmediateBypassForbidden { clip_id });
            }
            let _ = target.ticks_for_signature(sig)?;
        }
        clip.override_grid = grid;
        self.refresh_clip_immediate(clip_id);
        self.bump_seq();
        Ok(())
    }

    pub fn set_clip_immediate_bypass(
        &mut self,
        clip_id: u64,
        allowed: bool,
    ) -> Result<(), LaunchQuantizeError> {
        let clip = self
            .clips
            .get_mut(&clip_id)
            .ok_or(LaunchQuantizeError::ClipNotFound { clip_id })?;
        if !allowed && clip.override_grid == Some(QuantizationGrid::None) {
            return Err(LaunchQuantizeError::ImmediateBypassForbidden { clip_id });
        }
        clip.allow_immediate_bypass = allowed;
        self.refresh_clip_immediate(clip_id);
        self.bump_seq();
        Ok(())
    }

    pub fn resolve_clip(
        &self,
        clip_id: u64,
    ) -> Result<ResolvedQuantizeDecision, LaunchQuantizeError> {
        let clip = self
            .clips
            .get(&clip_id)
            .ok_or(LaunchQuantizeError::ClipNotFound { clip_id })?;
        let (effective_grid, source, overridden_by_global) = self.evaluate_priority(clip);
        let grid_ticks = effective_grid.ticks_for_signature(self.signature)?;
        Ok(ResolvedQuantizeDecision {
            clip_id,
            effective_grid,
            source,
            grid_ticks,
            immediate_bypass: effective_grid.is_immediate(),
            overridden_by_global,
        })
    }

    pub fn schedule_launch(
        &mut self,
        clip_id: u64,
        request_tick: u64,
    ) -> Result<LaunchSchedulePlan, LaunchQuantizeError> {
        let decision = self.resolve_clip(clip_id)?;
        let (scheduled_tick, late_compensated) = if decision.immediate_bypass {
            (request_tick, false)
        } else {
            let grid_ticks = decision.grid_ticks;
            let rem = request_tick % grid_ticks;
            if rem == 0 && self.policy.snap_exact_boundary_now {
                (request_tick, false)
            } else if rem > 0 && rem <= self.policy.late_trigger_window_ticks {
                (request_tick, true)
            } else {
                let delta = grid_ticks - rem;
                let target = request_tick
                    .checked_add(delta)
                    .ok_or(LaunchQuantizeError::TickOverflow)?;
                (target, false)
            }
        };
        let wait_ticks = scheduled_tick.saturating_sub(request_tick);
        let counter = self.decision_counts.entry(decision.source).or_insert(0);
        *counter = counter.saturating_add(1);
        self.bump_seq();
        Ok(LaunchSchedulePlan {
            clip_id,
            request_tick,
            scheduled_tick,
            wait_ticks,
            effective_grid: decision.effective_grid,
            source: decision.source,
            immediate_bypass: decision.immediate_bypass,
            late_compensated,
        })
    }

    pub fn schedule_batch(
        &mut self,
        requests: &[(u64, u64)],
    ) -> Result<BatchScheduleSummary, LaunchQuantizeError> {
        if requests.len() > self.policy.max_pending_entries {
            return Err(LaunchQuantizeError::BatchTooLarge {
                count: requests.len(),
                limit: self.policy.max_pending_entries,
            });
        }
        let mut plans = Vec::with_capacity(requests.len());
        let mut immediate_count = 0usize;
        let mut quantized_count = 0usize;
        let mut global_override_count = 0usize;
        let mut max_wait_ticks = 0u64;
        for &(clip_id, request_tick) in requests {
            let decision = self.resolve_clip(clip_id)?;
            if decision.overridden_by_global {
                global_override_count += 1;
            }
            let plan = self.schedule_launch(clip_id, request_tick)?;
            if plan.immediate_bypass {
                immediate_count += 1;
            } else {
                quantized_count += 1;
            }
            if plan.wait_ticks > max_wait_ticks {
                max_wait_ticks = plan.wait_ticks;
            }
            plans.push(plan);
        }
        Ok(BatchScheduleSummary {
            plans,
            immediate_count,
            quantized_count,
            global_override_count,
            max_wait_ticks,
        })
    }

    pub fn active_immediate_clip_ids(&self) -> Vec<u64> {
        self.active_immediate_clips.iter().copied().collect()
    }

    pub fn telemetry_snapshot(&self) -> QuantizeTelemetrySnapshot {
        QuantizeTelemetrySnapshot {
            total_clips: self.clips.len(),
            active_immediate_clips: self.active_immediate_clips.len(),
            track_default_count: self.track_defaults.len(),
            scene_default_count: self.scene_defaults.len(),
            history_seq: self.history_seq,
            decision_counts: self.decision_counts.clone(),
            fingerprint: self.compute_state_fingerprint(),
        }
    }

    pub fn compute_state_fingerprint(&self) -> u64 {
        let mut hash: u64 = 14695981039346656037;
        mix_u64(&mut hash, u64::from(self.signature.numerator));
        mix_u64(&mut hash, u64::from(self.signature.denominator));
        mix_u64(&mut hash, u64::from(self.signature.ppq));
        mix_u64(&mut hash, self.policy.global_default as u64);
        mix_u64(&mut hash, self.policy.global_override_mode as u64);
        mix_u64(
            &mut hash,
            self.policy
                .global_override_grid
                .map_or(255, |grid| grid as u64),
        );
        mix_u64(&mut hash, self.policy.late_trigger_window_ticks);
        mix_u64(&mut hash, u64::from(self.policy.snap_exact_boundary_now));
        mix_u64(&mut hash, self.history_seq);
        for (&track_id, &grid) in &self.track_defaults {
            mix_u64(&mut hash, u64::from(track_id));
            mix_u64(&mut hash, grid as u64);
        }
        for (&scene_id, &grid) in &self.scene_defaults {
            mix_u64(&mut hash, u64::from(scene_id));
            mix_u64(&mut hash, grid as u64);
        }
        for (&clip_id, clip) in &self.clips {
            mix_u64(&mut hash, clip_id);
            mix_u64(&mut hash, u64::from(clip.track_id));
            mix_u64(&mut hash, u64::from(clip.scene_id));
            mix_u64(
                &mut hash,
                clip.override_grid.map_or(255, |grid| grid as u64),
            );
            mix_u64(&mut hash, u64::from(clip.allow_immediate_bypass));
            mix_u64(&mut hash, u64::from(clip.lock_clip_priority));
        }
        hash
    }

    fn evaluate_priority(
        &self,
        clip: &ClipQuantizeConfig,
    ) -> (QuantizationGrid, QuantizeSource, bool) {
        let clip_immediate = clip.allow_immediate_bypass
            && matches!(clip.override_grid, Some(QuantizationGrid::None));

        match self.policy.global_override_mode {
            GlobalOverrideMode::ForceImmediateBypass => (
                QuantizationGrid::None,
                QuantizeSource::GlobalImmediateBypass,
                true,
            ),
            GlobalOverrideMode::ForceGlobalGrid => {
                let grid = self
                    .policy
                    .global_override_grid
                    .unwrap_or(self.policy.global_default);
                (grid, QuantizeSource::GlobalForced, true)
            }
            GlobalOverrideMode::OverrideAllExceptImmediate => {
                if clip_immediate {
                    (
                        QuantizationGrid::None,
                        QuantizeSource::ClipImmediateBypass,
                        false,
                    )
                } else if clip.lock_clip_priority {
                    if let Some(clip_grid) = clip.override_grid {
                        (clip_grid, QuantizeSource::ClipOverride, false)
                    } else {
                        let grid = self
                            .policy
                            .global_override_grid
                            .unwrap_or(self.policy.global_default);
                        (grid, QuantizeSource::GlobalForced, true)
                    }
                } else {
                    let grid = self
                        .policy
                        .global_override_grid
                        .unwrap_or(self.policy.global_default);
                    (grid, QuantizeSource::GlobalForced, true)
                }
            }
            GlobalOverrideMode::OverrideOnlyUnsetClips => {
                if let Some(clip_grid) = clip.override_grid {
                    if clip_grid.is_immediate() && clip.allow_immediate_bypass {
                        (
                            QuantizationGrid::None,
                            QuantizeSource::ClipImmediateBypass,
                            false,
                        )
                    } else {
                        (clip_grid, QuantizeSource::ClipOverride, false)
                    }
                } else if let Some(grid) = self.policy.global_override_grid {
                    (grid, QuantizeSource::GlobalOverrideFallback, true)
                } else {
                    self.resolve_hierarchy_only(clip)
                }
            }
            GlobalOverrideMode::FollowHierarchy => self.resolve_hierarchy_only(clip),
        }
    }

    fn resolve_hierarchy_only(
        &self,
        clip: &ClipQuantizeConfig,
    ) -> (QuantizationGrid, QuantizeSource, bool) {
        if let Some(clip_grid) = clip.override_grid {
            if clip_grid.is_immediate() && clip.allow_immediate_bypass {
                return (
                    QuantizationGrid::None,
                    QuantizeSource::ClipImmediateBypass,
                    false,
                );
            }
            return (clip_grid, QuantizeSource::ClipOverride, false);
        }
        if let Some(&track_grid) = self.track_defaults.get(&clip.track_id) {
            return (track_grid, QuantizeSource::TrackDefault, false);
        }
        if let Some(&scene_grid) = self.scene_defaults.get(&clip.scene_id) {
            return (scene_grid, QuantizeSource::SceneDefault, false);
        }
        (
            self.policy.global_default,
            QuantizeSource::GlobalDefault,
            false,
        )
    }

    fn refresh_clip_immediate(&mut self, clip_id: u64) {
        if let Some(clip) = self.clips.get(&clip_id) {
            let (grid, _, _) = self.evaluate_priority(clip);
            if grid.is_immediate() {
                self.active_immediate_clips.insert(clip_id);
            } else {
                self.active_immediate_clips.remove(&clip_id);
            }
        }
    }

    fn rebuild_immediate_index(&mut self) {
        let clip_ids: Vec<u64> = self.clips.keys().copied().collect();
        self.active_immediate_clips.clear();
        for clip_id in clip_ids {
            self.refresh_clip_immediate(clip_id);
        }
    }

    fn bump_seq(&mut self) {
        self.history_seq = self.history_seq.saturating_add(1);
    }
}

fn mix_u64(hash: &mut u64, value: u64) {
    let bytes = value.to_le_bytes();
    for byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(1099511628211);
    }
}

#[cfg(test)]
mod tests;
