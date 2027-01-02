use core::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SceneTempoLaunchError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(&self) -> Result<(), SceneTempoLaunchError> {
        if self.numerator == 0 || self.numerator > 32 {
            return Err(SceneTempoLaunchError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
                reason: "拍号分子必须在 1 到 32 之间".to_string(),
            });
        }
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_denom {
            return Err(SceneTempoLaunchError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
                reason: "拍号分母必须为 1、2、4、8、16 或 32".to_string(),
            });
        }
        Ok(())
    }

    pub fn quarter_notes_per_bar(&self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }

    pub fn bar_ticks(&self, ppq: u32) -> Result<u64, SceneTempoLaunchError> {
        self.validate()?;
        if ppq < 24 || ppq > 9600 || ppq % 4 != 0 {
            return Err(SceneTempoLaunchError::InvalidTransport(
                "每四分音符刻度数必须在 24 到 9600 之间且能被 4 整除".to_string(),
            ));
        }
        let numer = u64::from(self.numerator);
        let denom = u64::from(self.denominator);
        let raw = u64::from(ppq)
            .checked_mul(4)
            .and_then(|v| v.checked_mul(numer))
            .ok_or(SceneTempoLaunchError::TickOverflow)?;
        if raw % denom != 0 {
            return Err(SceneTempoLaunchError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
                reason: "当前刻度分辨率无法整除该拍号的小节长度".to_string(),
            });
        }
        Ok(raw / denom)
    }

    pub fn beat_ticks(&self, ppq: u32) -> Result<u64, SceneTempoLaunchError> {
        self.validate()?;
        if ppq < 24 || ppq > 9600 || ppq % 4 != 0 {
            return Err(SceneTempoLaunchError::InvalidTransport(
                "每四分音符刻度数必须在 24 到 9600 之间且能被 4 整除".to_string(),
            ));
        }
        let denom = u64::from(self.denominator);
        let raw = u64::from(ppq)
            .checked_mul(4)
            .ok_or(SceneTempoLaunchError::TickOverflow)?;
        if raw % denom != 0 {
            return Err(SceneTempoLaunchError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
                reason: "当前刻度分辨率无法整除该拍号的单拍长度".to_string(),
            });
        }
        Ok(raw / denom)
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

impl fmt::Display for TimeSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchQuantization {
    None,
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    Bar(u16),
    NextDownbeat,
}

impl LaunchQuantization {
    pub fn validate(&self) -> Result<(), SceneTempoLaunchError> {
        if let Self::Bar(bars) = self
            && (*bars == 0 || *bars > 64)
        {
            return Err(SceneTempoLaunchError::InvalidQuantization(
                "小节量化跨度必须在 1 到 64 小节之间".to_string(),
            ));
        }
        Ok(())
    }

    pub fn step_ticks(
        &self,
        time_sig: TimeSignature,
        ppq: u32,
    ) -> Result<u64, SceneTempoLaunchError> {
        self.validate()?;
        if ppq < 24 || ppq > 9600 || ppq % 4 != 0 {
            return Err(SceneTempoLaunchError::InvalidTransport(
                "每四分音符刻度数必须在 24 到 9600 之间且能被 4 整除".to_string(),
            ));
        }
        let q = u64::from(ppq);
        match self {
            Self::None => Ok(0),
            Self::Sixteenth => Ok(q / 4),
            Self::Eighth => Ok(q / 2),
            Self::Quarter => Ok(q),
            Self::Half => q.checked_mul(2).ok_or(SceneTempoLaunchError::TickOverflow),
            Self::NextDownbeat => time_sig.bar_ticks(ppq),
            Self::Bar(bars) => time_sig
                .bar_ticks(ppq)?
                .checked_mul(u64::from(*bars))
                .ok_or(SceneTempoLaunchError::TickOverflow),
        }
    }

    pub fn boundary_tick(
        &self,
        current_tick: u64,
        time_sig: TimeSignature,
        ppq: u32,
    ) -> Result<u64, SceneTempoLaunchError> {
        let step = self.step_ticks(time_sig, ppq)?;
        if step == 0 {
            return Ok(current_tick);
        }
        align_up_tick(current_tick, step)
    }

    pub fn is_aligned(
        &self,
        tick: u64,
        time_sig: TimeSignature,
        ppq: u32,
    ) -> Result<bool, SceneTempoLaunchError> {
        let step = self.step_ticks(time_sig, ppq)?;
        if step == 0 {
            return Ok(true);
        }
        Ok(tick % step == 0)
    }
}

fn align_up_tick(tick: u64, step: u64) -> Result<u64, SceneTempoLaunchError> {
    if step == 0 {
        return Ok(tick);
    }
    let rem = tick % step;
    if rem == 0 {
        return Ok(tick);
    }
    tick.checked_add(step - rem)
        .ok_or(SceneTempoLaunchError::TickOverflow)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoChangeCurve {
    Step,
    LinearRamp { duration_beats: u32 },
}

impl TempoChangeCurve {
    pub fn validate(&self) -> Result<(), SceneTempoLaunchError> {
        if let Self::LinearRamp { duration_beats } = self
            && (*duration_beats == 0 || *duration_beats > 512)
        {
            return Err(SceneTempoLaunchError::InvalidCurve(
                "线性变速斜坡拍数必须在 1 到 512 之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictSource {
    DefaultProject,
    MidiClockFollower,
    SetlistCue,
    ArrangementMarker,
    SceneLaunch,
    ManualOverride,
}

impl ConflictSource {
    pub fn default_priority(&self) -> u8 {
        match self {
            Self::DefaultProject => 10,
            Self::MidiClockFollower => 25,
            Self::SetlistCue => 40,
            Self::ArrangementMarker => 55,
            Self::SceneLaunch => 70,
            Self::ManualOverride => 95,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::DefaultProject => "工程默认值",
            Self::MidiClockFollower => "外部时钟同步",
            Self::SetlistCue => "曲目单提示",
            Self::ArrangementMarker => "编曲时间轴标记",
            Self::SceneLaunch => "现场场景触发",
            Self::ManualOverride => "手动强制覆盖",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConflictResolutionStrategy {
    HigherPriorityWins,
    LatestIssueWins,
    RejectOnConflict,
    MergeIndependentFields,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SceneTempoTimeSigSpec {
    pub scene_id: String,
    pub scene_name: String,
    pub target_bpm: Option<f64>,
    pub target_time_sig: Option<TimeSignature>,
    pub quantization: LaunchQuantization,
    pub curve: TempoChangeCurve,
    pub source: ConflictSource,
    pub priority_override: Option<u8>,
    pub issued_at_tick: u64,
    pub issued_seq: u64,
    pub allow_mid_bar_meter_change: bool,
}

impl SceneTempoTimeSigSpec {
    pub fn effective_priority(&self) -> u8 {
        self.priority_override
            .unwrap_or_else(|| self.source.default_priority())
    }

    pub fn has_change(&self) -> bool {
        self.target_bpm.is_some() || self.target_time_sig.is_some()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportSnapshot {
    pub current_tick: u64,
    pub current_bpm: f64,
    pub current_time_sig: TimeSignature,
    pub ppq: u32,
    pub is_playing: bool,
    pub is_external_sync_locked: bool,
}

impl TransportSnapshot {
    pub fn validate(&self) -> Result<(), SceneTempoLaunchError> {
        if !self.current_bpm.is_finite() || self.current_bpm <= 0.0 || self.current_bpm > 999.0 {
            return Err(SceneTempoLaunchError::InvalidTransport(
                "当前传输速度必须是大于 0 且不超过 999 的有限数值".to_string(),
            ));
        }
        self.current_time_sig.validate()?;
        if self.ppq < 24 || self.ppq > 9600 || self.ppq % 4 != 0 {
            return Err(SceneTempoLaunchError::InvalidTransport(
                "每四分音符刻度数必须在 24 到 9600 之间且能被 4 整除".to_string(),
            ));
        }
        Ok(())
    }

    pub fn tick_to_bar_beat(&self, tick: u64) -> Result<(u64, u32), SceneTempoLaunchError> {
        let bar_ticks = self.current_time_sig.bar_ticks(self.ppq)?;
        let beat_ticks = self.current_time_sig.beat_ticks(self.ppq)?;
        let bar = (tick / bar_ticks) + 1;
        let in_bar = tick % bar_ticks;
        let beat = u32::try_from((in_bar / beat_ticks) + 1)
            .map_err(|_| SceneTempoLaunchError::TickOverflow)?;
        Ok((bar, beat))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValidationPolicy {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub max_bpm_step_delta: Option<f64>,
    pub forbid_tempo_override_when_ext_sync: bool,
    pub forbid_mid_bar_meter_change: bool,
    pub conflict_strategy: ConflictResolutionStrategy,
    pub max_pending_launches: usize,
}

impl Default for ValidationPolicy {
    fn default() -> Self {
        Self {
            min_bpm: 20.0,
            max_bpm: 999.0,
            max_bpm_step_delta: None,
            forbid_tempo_override_when_ext_sync: true,
            forbid_mid_bar_meter_change: true,
            conflict_strategy: ConflictResolutionStrategy::HigherPriorityWins,
            max_pending_launches: 64,
        }
    }
}

impl ValidationPolicy {
    pub fn validate(&self) -> Result<(), SceneTempoLaunchError> {
        if !self.min_bpm.is_finite() || !self.max_bpm.is_finite() {
            return Err(SceneTempoLaunchError::InvalidPolicy(
                "速度上下限必须为有限数值".to_string(),
            ));
        }
        if self.min_bpm <= 0.0 || self.max_bpm > 999.0 || self.min_bpm > self.max_bpm {
            return Err(SceneTempoLaunchError::InvalidPolicy(
                "速度上下限范围非法".to_string(),
            ));
        }
        if let Some(delta) = self.max_bpm_step_delta
            && (!delta.is_finite() || delta <= 0.0)
        {
            return Err(SceneTempoLaunchError::InvalidPolicy(
                "单步最大速度跳变必须为正有限数值".to_string(),
            ));
        }
        if self.max_pending_launches == 0 {
            return Err(SceneTempoLaunchError::InvalidPolicy(
                "待生效队列容量上限必须大于 0".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchDecisionStatus {
    Scheduled,
    ScheduledImmediate,
    Superseded,
    Merged,
    NoOp,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveChange {
    pub scene_id: String,
    pub scene_name: String,
    pub target_bpm: Option<f64>,
    pub target_time_sig: Option<TimeSignature>,
    pub effective_tick: u64,
    pub effective_bar: u64,
    pub effective_beat: u32,
    pub curve: TempoChangeCurve,
    pub source: ConflictSource,
    pub priority: u8,
    pub issued_at_tick: u64,
    pub issued_seq: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaunchValidationOutcome {
    pub status: LaunchDecisionStatus,
    pub effective: Option<EffectiveChange>,
    pub superseded_scene_ids: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneTempoLaunchError {
    InvalidSceneId(String),
    InvalidBpm {
        value_bits: u64,
        reason: String,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
        reason: String,
    },
    InvalidQuantization(String),
    InvalidCurve(String),
    InvalidTransport(String),
    InvalidPolicy(String),
    InvalidPriority(u8),
    ExternalSyncLocked(String),
    MidBarMeterChangeForbidden {
        current_tick: u64,
        bar_start_tick: u64,
    },
    BpmStepTooLarge {
        current_x100: u32,
        target_x100: u32,
        max_delta_x100: u32,
    },
    QueueCapacityExceeded {
        limit: usize,
    },
    ConflictRejected {
        scene_id: String,
        existing_scene_id: String,
        effective_tick: u64,
    },
    SceneNotFound(String),
    TickOverflow,
}

impl fmt::Display for SceneTempoLaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSceneId(msg) => write!(f, "场景标识非法：{}", msg),
            Self::InvalidBpm { value_bits, reason } => {
                write!(
                    f,
                    "目标速度非法（{}）：{}",
                    f64::from_bits(*value_bits),
                    reason
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
                reason,
            } => write!(f, "拍号非法（{}/{}）：{}", numerator, denominator, reason),
            Self::InvalidQuantization(msg) => write!(f, "量化设置非法：{}", msg),
            Self::InvalidCurve(msg) => write!(f, "变速曲线非法：{}", msg),
            Self::InvalidTransport(msg) => write!(f, "传输快照非法：{}", msg),
            Self::InvalidPolicy(msg) => write!(f, "校验策略非法：{}", msg),
            Self::InvalidPriority(p) => write!(f, "覆盖优先级非法（{}），必须在 0 到 100 之间", p),
            Self::ExternalSyncLocked(msg) => write!(f, "外部时钟已锁定，拒绝变速：{}", msg),
            Self::MidBarMeterChangeForbidden {
                current_tick,
                bar_start_tick,
            } => write!(
                f,
                "禁止在小节中途变更拍号（当前刻度 {}，小节起始刻度 {}）",
                current_tick, bar_start_tick
            ),
            Self::BpmStepTooLarge {
                current_x100,
                target_x100,
                max_delta_x100,
            } => write!(
                f,
                "速度跳变超出允许上限（当前 {:.2}，目标 {:.2}，最大允许 {:.2}）",
                f64::from(*current_x100) / 100.0,
                f64::from(*target_x100) / 100.0,
                f64::from(*max_delta_x100) / 100.0
            ),
            Self::QueueCapacityExceeded { limit } => {
                write!(f, "待生效场景变更队列已满（上限 {}）", limit)
            }
            Self::ConflictRejected {
                scene_id,
                existing_scene_id,
                effective_tick,
            } => write!(
                f,
                "刻度 {} 存在冲突：场景 {} 与已排队场景 {} 冲突，策略拒绝",
                effective_tick, scene_id, existing_scene_id
            ),
            Self::SceneNotFound(id) => write!(f, "未找到待生效场景：{}", id),
            Self::TickOverflow => write!(f, "刻度计算发生溢出"),
        }
    }
}

impl Error for SceneTempoLaunchError {}

#[derive(Debug, Clone)]
pub struct SceneTempoLaunchValidator {
    policy: ValidationPolicy,
    pending_by_tick: BTreeMap<u64, EffectiveChange>,
    scene_tick_index: BTreeMap<String, u64>,
}

impl SceneTempoLaunchValidator {
    pub fn new(policy: ValidationPolicy) -> Result<Self, SceneTempoLaunchError> {
        policy.validate()?;
        Ok(Self {
            policy,
            pending_by_tick: BTreeMap::new(),
            scene_tick_index: BTreeMap::new(),
        })
    }

    pub fn policy(&self) -> &ValidationPolicy {
        &self.policy
    }

    pub fn pending_count(&self) -> usize {
        self.pending_by_tick.len()
    }

    pub fn pending_at(&self, tick: u64) -> Option<&EffectiveChange> {
        self.pending_by_tick.get(&tick)
    }

    pub fn all_pending(&self) -> Vec<EffectiveChange> {
        self.pending_by_tick.values().cloned().collect()
    }

    pub fn evaluate_preview(
        &self,
        spec: &SceneTempoTimeSigSpec,
        transport: &TransportSnapshot,
    ) -> Result<LaunchValidationOutcome, SceneTempoLaunchError> {
        let mut warnings = Vec::new();
        let candidate = self.validate_spec_and_build(spec, transport, &mut warnings)?;
        let Some(candidate) = candidate else {
            return Ok(LaunchValidationOutcome {
                status: LaunchDecisionStatus::NoOp,
                effective: None,
                superseded_scene_ids: Vec::new(),
                warnings,
            });
        };

        let status_if_immediate = if candidate.effective_tick == transport.current_tick {
            LaunchDecisionStatus::ScheduledImmediate
        } else {
            LaunchDecisionStatus::Scheduled
        };

        let Some(existing) = self.pending_by_tick.get(&candidate.effective_tick) else {
            return Ok(LaunchValidationOutcome {
                status: status_if_immediate,
                effective: Some(candidate),
                superseded_scene_ids: Vec::new(),
                warnings,
            });
        };

        self.resolve_pair(existing, &candidate, status_if_immediate, warnings)
    }

    pub fn validate_and_schedule(
        &mut self,
        spec: &SceneTempoTimeSigSpec,
        transport: &TransportSnapshot,
    ) -> Result<LaunchValidationOutcome, SceneTempoLaunchError> {
        let outcome = self.evaluate_preview(spec, transport)?;
        let Some(ref eff) = outcome.effective else {
            return Ok(outcome);
        };

        if matches!(outcome.status, LaunchDecisionStatus::Superseded) {
            return Ok(outcome);
        }

        let replacing_same_tick = self.pending_by_tick.contains_key(&eff.effective_tick);
        if !replacing_same_tick
            && !self.scene_tick_index.contains_key(&eff.scene_id)
            && self.pending_by_tick.len() >= self.policy.max_pending_launches
        {
            return Err(SceneTempoLaunchError::QueueCapacityExceeded {
                limit: self.policy.max_pending_launches,
            });
        }

        for superseded_id in &outcome.superseded_scene_ids {
            self.scene_tick_index.remove(superseded_id);
        }

        if let Some(prev_tick) = self.scene_tick_index.remove(&eff.scene_id)
            && prev_tick != eff.effective_tick
        {
            self.pending_by_tick.remove(&prev_tick);
        }

        self.scene_tick_index
            .insert(eff.scene_id.clone(), eff.effective_tick);
        self.pending_by_tick.insert(eff.effective_tick, eff.clone());

        Ok(outcome)
    }

    pub fn pop_due(&mut self, up_to_tick: u64) -> Vec<EffectiveChange> {
        let due_ticks: Vec<u64> = self
            .pending_by_tick
            .range(..=up_to_tick)
            .map(|(tick, _)| *tick)
            .collect();
        let mut drained = Vec::with_capacity(due_ticks.len());
        for tick in due_ticks {
            if let Some(item) = self.pending_by_tick.remove(&tick) {
                self.scene_tick_index.remove(&item.scene_id);
                drained.push(item);
            }
        }
        drained
    }

    pub fn cancel_scene(
        &mut self,
        scene_id: &str,
    ) -> Result<EffectiveChange, SceneTempoLaunchError> {
        let Some(tick) = self.scene_tick_index.remove(scene_id) else {
            return Err(SceneTempoLaunchError::SceneNotFound(scene_id.to_string()));
        };
        let Some(removed) = self.pending_by_tick.remove(&tick) else {
            return Err(SceneTempoLaunchError::SceneNotFound(scene_id.to_string()));
        };
        Ok(removed)
    }

    pub fn clear(&mut self) {
        self.pending_by_tick.clear();
        self.scene_tick_index.clear();
    }

    pub fn resolve_batch_at_boundaries(
        &self,
        specs: &[SceneTempoTimeSigSpec],
        transport: &TransportSnapshot,
    ) -> Result<Vec<LaunchValidationOutcome>, SceneTempoLaunchError> {
        let mut grouped: BTreeMap<u64, Vec<EffectiveChange>> = BTreeMap::new();
        let mut no_ops = Vec::new();
        let mut warnings_by_tick: BTreeMap<u64, Vec<String>> = BTreeMap::new();

        for spec in specs {
            let mut warnings = Vec::new();
            let candidate = self.validate_spec_and_build(spec, transport, &mut warnings)?;
            match candidate {
                Some(eff) => {
                    let tick = eff.effective_tick;
                    warnings_by_tick.entry(tick).or_default().extend(warnings);
                    grouped.entry(tick).or_default().push(eff);
                }
                None => no_ops.push(LaunchValidationOutcome {
                    status: LaunchDecisionStatus::NoOp,
                    effective: None,
                    superseded_scene_ids: Vec::new(),
                    warnings,
                }),
            }
        }

        let mut results = Vec::new();
        for (tick, items) in grouped {
            let mut warnings = warnings_by_tick.remove(&tick).unwrap_or_default();
            let Some((first, rest)) = items.split_first() else {
                continue;
            };
            let base_status = if tick == transport.current_tick {
                LaunchDecisionStatus::ScheduledImmediate
            } else {
                LaunchDecisionStatus::Scheduled
            };
            let mut current = first.clone();
            let mut superseded = BTreeSet::new();
            let mut status = base_status;

            for next in rest {
                let step = self.resolve_pair(&current, next, base_status, Vec::new())?;
                warnings.extend(step.warnings);
                for sid in step.superseded_scene_ids {
                    superseded.insert(sid);
                }
                if let Some(winner) = step.effective {
                    current = winner;
                }
                if matches!(step.status, LaunchDecisionStatus::Merged) {
                    status = LaunchDecisionStatus::Merged;
                }
            }

            results.push(LaunchValidationOutcome {
                status,
                effective: Some(current),
                superseded_scene_ids: superseded.into_iter().collect(),
                warnings,
            });
        }

        results.extend(no_ops);
        Ok(results)
    }

    fn validate_spec_and_build(
        &self,
        spec: &SceneTempoTimeSigSpec,
        transport: &TransportSnapshot,
        warnings: &mut Vec<String>,
    ) -> Result<Option<EffectiveChange>, SceneTempoLaunchError> {
        transport.validate()?;
        if spec.scene_id.trim().is_empty() {
            return Err(SceneTempoLaunchError::InvalidSceneId(
                "场景标识不能为空".to_string(),
            ));
        }
        spec.quantization.validate()?;
        spec.curve.validate()?;

        if let Some(p) = spec.priority_override
            && p > 100
        {
            return Err(SceneTempoLaunchError::InvalidPriority(p));
        }

        if let Some(bpm) = spec.target_bpm {
            if !bpm.is_finite() {
                return Err(SceneTempoLaunchError::InvalidBpm {
                    value_bits: bpm.to_bits(),
                    reason: "目标速度必须为有限数值".to_string(),
                });
            }
            if bpm < self.policy.min_bpm || bpm > self.policy.max_bpm {
                return Err(SceneTempoLaunchError::InvalidBpm {
                    value_bits: bpm.to_bits(),
                    reason: format!(
                        "目标速度超出允许范围（{:.2} 到 {:.2}）",
                        self.policy.min_bpm, self.policy.max_bpm
                    ),
                });
            }
            if self.policy.forbid_tempo_override_when_ext_sync
                && transport.is_external_sync_locked
                && !matches!(spec.source, ConflictSource::MidiClockFollower)
            {
                return Err(SceneTempoLaunchError::ExternalSyncLocked(
                    "仅允许外部时钟源调整速度".to_string(),
                ));
            }
            if let Some(max_delta) = self.policy.max_bpm_step_delta {
                let delta = (bpm - transport.current_bpm).abs();
                if delta > max_delta {
                    return Err(SceneTempoLaunchError::BpmStepTooLarge {
                        current_x100: to_x100(transport.current_bpm),
                        target_x100: to_x100(bpm),
                        max_delta_x100: to_x100(max_delta),
                    });
                }
            }
        }

        if let Some(sig) = spec.target_time_sig {
            sig.validate()?;
            let _ = sig.bar_ticks(transport.ppq)?;
        }

        if !spec.has_change() {
            return Ok(None);
        }

        let effective_tick = spec.quantization.boundary_tick(
            transport.current_tick,
            transport.current_time_sig,
            transport.ppq,
        )?;

        if spec.target_time_sig.is_some() {
            let bar_ticks = transport.current_time_sig.bar_ticks(transport.ppq)?;
            let on_bar_boundary = effective_tick % bar_ticks == 0;
            if !on_bar_boundary {
                let bar_start_tick = (effective_tick / bar_ticks) * bar_ticks;
                if self.policy.forbid_mid_bar_meter_change && !spec.allow_mid_bar_meter_change {
                    return Err(SceneTempoLaunchError::MidBarMeterChangeForbidden {
                        current_tick: effective_tick,
                        bar_start_tick,
                    });
                }
                warnings.push("拍号变更未落在小节起始边界，已按允许标记放行".to_string());
            }
        }

        if !transport.is_playing && effective_tick != transport.current_tick {
            warnings.push("传输当前处于停止状态，量化边界已按当前位置计算".to_string());
        }

        let (effective_bar, effective_beat) = transport.tick_to_bar_beat(effective_tick)?;

        Ok(Some(EffectiveChange {
            scene_id: spec.scene_id.clone(),
            scene_name: spec.scene_name.clone(),
            target_bpm: spec.target_bpm,
            target_time_sig: spec.target_time_sig,
            effective_tick,
            effective_bar,
            effective_beat,
            curve: spec.curve,
            source: spec.source,
            priority: spec.effective_priority(),
            issued_at_tick: spec.issued_at_tick,
            issued_seq: spec.issued_seq,
        }))
    }

    fn resolve_pair(
        &self,
        existing: &EffectiveChange,
        incoming: &EffectiveChange,
        scheduled_status: LaunchDecisionStatus,
        mut warnings: Vec<String>,
    ) -> Result<LaunchValidationOutcome, SceneTempoLaunchError> {
        match self.policy.conflict_strategy {
            ConflictResolutionStrategy::RejectOnConflict => {
                if existing.scene_id == incoming.scene_id {
                    return Ok(LaunchValidationOutcome {
                        status: scheduled_status,
                        effective: Some(incoming.clone()),
                        superseded_scene_ids: Vec::new(),
                        warnings,
                    });
                }
                Err(SceneTempoLaunchError::ConflictRejected {
                    scene_id: incoming.scene_id.clone(),
                    existing_scene_id: existing.scene_id.clone(),
                    effective_tick: incoming.effective_tick,
                })
            }
            ConflictResolutionStrategy::LatestIssueWins => {
                if compare_recency(incoming, existing) == Ordering::Greater
                    || existing.scene_id == incoming.scene_id
                {
                    let mut superseded = Vec::new();
                    if existing.scene_id != incoming.scene_id {
                        superseded.push(existing.scene_id.clone());
                        warnings.push(format!(
                            "同一生效边界按最新触发覆盖旧场景 {}",
                            existing.scene_id
                        ));
                    }
                    Ok(LaunchValidationOutcome {
                        status: scheduled_status,
                        effective: Some(incoming.clone()),
                        superseded_scene_ids: superseded,
                        warnings,
                    })
                } else {
                    warnings.push(format!(
                        "来料触发早于已排队场景 {}，已保留既有调度",
                        existing.scene_id
                    ));
                    Ok(LaunchValidationOutcome {
                        status: LaunchDecisionStatus::Superseded,
                        effective: Some(existing.clone()),
                        superseded_scene_ids: vec![incoming.scene_id.clone()],
                        warnings,
                    })
                }
            }
            ConflictResolutionStrategy::HigherPriorityWins => {
                let cmp = compare_priority_then_recency(incoming, existing);
                if cmp != Ordering::Less || existing.scene_id == incoming.scene_id {
                    let mut superseded = Vec::new();
                    if existing.scene_id != incoming.scene_id {
                        superseded.push(existing.scene_id.clone());
                        warnings.push(format!(
                            "场景 {} 优先级更高，已替换原定场景 {}",
                            incoming.scene_id, existing.scene_id
                        ));
                    }
                    Ok(LaunchValidationOutcome {
                        status: scheduled_status,
                        effective: Some(incoming.clone()),
                        superseded_scene_ids: superseded,
                        warnings,
                    })
                } else {
                    warnings.push(format!(
                        "场景 {} 优先级低于既有场景 {}，未生效",
                        incoming.scene_id, existing.scene_id
                    ));
                    Ok(LaunchValidationOutcome {
                        status: LaunchDecisionStatus::Superseded,
                        effective: Some(existing.clone()),
                        superseded_scene_ids: vec![incoming.scene_id.clone()],
                        warnings,
                    })
                }
            }
            ConflictResolutionStrategy::MergeIndependentFields => {
                let incoming_wins =
                    compare_priority_then_recency(incoming, existing) != Ordering::Less;
                let (primary, secondary) = if incoming_wins {
                    (incoming, existing)
                } else {
                    (existing, incoming)
                };
                let merged_bpm = primary.target_bpm.or(secondary.target_bpm);
                let merged_sig = primary.target_time_sig.or(secondary.target_time_sig);
                let actually_merged = (primary.target_bpm.is_none()
                    && secondary.target_bpm.is_some())
                    || (primary.target_time_sig.is_none() && secondary.target_time_sig.is_some());
                let merged = EffectiveChange {
                    scene_id: primary.scene_id.clone(),
                    scene_name: primary.scene_name.clone(),
                    target_bpm: merged_bpm,
                    target_time_sig: merged_sig,
                    effective_tick: primary.effective_tick,
                    effective_bar: primary.effective_bar,
                    effective_beat: primary.effective_beat,
                    curve: primary.curve,
                    source: primary.source,
                    priority: primary.priority,
                    issued_at_tick: primary.issued_at_tick,
                    issued_seq: primary.issued_seq,
                };
                let mut superseded = Vec::new();
                if existing.scene_id != primary.scene_id {
                    superseded.push(existing.scene_id.clone());
                } else if incoming.scene_id != primary.scene_id {
                    superseded.push(incoming.scene_id.clone());
                }
                if actually_merged {
                    warnings.push(format!(
                        "已合并 {} 与 {} 的独立速度与拍号字段",
                        existing.scene_id, incoming.scene_id
                    ));
                    Ok(LaunchValidationOutcome {
                        status: LaunchDecisionStatus::Merged,
                        effective: Some(merged),
                        superseded_scene_ids: superseded,
                        warnings,
                    })
                } else if incoming_wins || existing.scene_id == incoming.scene_id {
                    Ok(LaunchValidationOutcome {
                        status: scheduled_status,
                        effective: Some(merged),
                        superseded_scene_ids: superseded,
                        warnings,
                    })
                } else {
                    Ok(LaunchValidationOutcome {
                        status: LaunchDecisionStatus::Superseded,
                        effective: Some(merged),
                        superseded_scene_ids: superseded,
                        warnings,
                    })
                }
            }
        }
    }
}

fn compare_recency(a: &EffectiveChange, b: &EffectiveChange) -> Ordering {
    a.issued_at_tick
        .cmp(&b.issued_at_tick)
        .then_with(|| a.issued_seq.cmp(&b.issued_seq))
        .then_with(|| a.scene_id.cmp(&b.scene_id))
}

fn compare_priority_then_recency(a: &EffectiveChange, b: &EffectiveChange) -> Ordering {
    a.priority
        .cmp(&b.priority)
        .then_with(|| compare_recency(a, b))
}

fn to_x100(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let scaled = (value * 100.0).round();
    if scaled >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        scaled as u32
    }
}

#[cfg(test)]
mod tests;
