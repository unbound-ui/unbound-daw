use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SceneId(u32);

impl SceneId {
    pub fn new(raw: u32) -> Result<Self, SceneTempoSigError> {
        if raw == 0 {
            return Err(SceneTempoSigError::InvalidSceneId);
        }
        Ok(Self(raw))
    }

    pub fn value(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TempoBpm {
    milli_bpm: u32,
}

impl TempoBpm {
    pub fn min_milli_bpm() -> u32 {
        20_000
    }

    pub fn max_milli_bpm() -> u32 {
        400_000
    }

    pub fn from_millis(milli_bpm: u32) -> Result<Self, SceneTempoSigError> {
        if milli_bpm < Self::min_milli_bpm() || milli_bpm > Self::max_milli_bpm() {
            return Err(SceneTempoSigError::TempoOutOfRange {
                milli_bpm,
                min_milli_bpm: Self::min_milli_bpm(),
                max_milli_bpm: Self::max_milli_bpm(),
            });
        }
        Ok(Self { milli_bpm })
    }

    pub fn from_bpm_int(bpm: u16) -> Result<Self, SceneTempoSigError> {
        let milli = u32::from(bpm).saturating_mul(1_000);
        Self::from_millis(milli)
    }

    pub fn as_millis(self) -> u32 {
        self.milli_bpm
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.milli_bpm) / 1_000.0
    }

    pub fn samples_per_beat(self, sample_rate_hz: u32) -> Result<u64, SceneTempoSigError> {
        if sample_rate_hz < 8_000 || sample_rate_hz > 384_000 {
            return Err(SceneTempoSigError::InvalidSampleRate { sample_rate_hz });
        }
        let numerator = u128::from(sample_rate_hz) * 60_000u128;
        let denom = u128::from(self.milli_bpm);
        let rounded = (numerator + denom / 2) / denom;
        u64::try_from(rounded).map_err(|_| SceneTempoSigError::NumericOverflow)
    }

    pub fn samples_per_bar(
        self,
        sample_rate_hz: u32,
        signature: TimeSignature,
    ) -> Result<u64, SceneTempoSigError> {
        if sample_rate_hz < 8_000 || sample_rate_hz > 384_000 {
            return Err(SceneTempoSigError::InvalidSampleRate { sample_rate_hz });
        }
        let numerator =
            u128::from(sample_rate_hz) * 60_000u128 * 4u128 * u128::from(signature.numerator());
        let denom = u128::from(self.milli_bpm) * u128::from(signature.denominator());
        let rounded = (numerator + denom / 2) / denom;
        u64::try_from(rounded).map_err(|_| SceneTempoSigError::NumericOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    numerator: u8,
    denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SceneTempoSigError> {
        if numerator == 0 || numerator > 32 {
            return Err(SceneTempoSigError::InvalidNumerator { numerator });
        }
        if !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
            return Err(SceneTempoSigError::InvalidDenominator { denominator });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn numerator(self) -> u8 {
        self.numerator
    }

    pub fn denominator(self) -> u8 {
        self.denominator
    }

    pub fn ticks_per_beat(self, ppq: u32) -> Result<u64, SceneTempoSigError> {
        if ppq < 24 || ppq > 9_600 {
            return Err(SceneTempoSigError::InvalidPpq { ppq });
        }
        let raw = u64::from(ppq) * 4u64;
        let denom = u64::from(self.denominator);
        if raw % denom != 0 {
            return Err(SceneTempoSigError::SubdivisionNotDivisible {
                ppq,
                denominator: self.denominator,
            });
        }
        Ok(raw / denom)
    }

    pub fn ticks_per_bar(self, ppq: u32) -> Result<u64, SceneTempoSigError> {
        let per_beat = self.ticks_per_beat(ppq)?;
        per_beat
            .checked_mul(u64::from(self.numerator))
            .ok_or(SceneTempoSigError::NumericOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OverrideConflictPolicy {
    Reject,
    ReplacePending,
    QueueAfterCurrent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LaunchQuantization {
    Immediate,
    Beat(u8),
    Subdivision { denominator: u8 },
    Bar(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TempoTransitionMode {
    Instant,
    LinearRamp { beats: u16 },
    ExponentialRamp { beats: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SignatureBoundaryPolicy {
    DeferToNextBar,
    CutAtQuantizationBoundary,
    WaitForDownbeatOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LaunchOrigin {
    ControllerPad,
    KeyboardShortcut,
    FollowAction,
    TimelineCue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportPosition {
    pub bar: u64,
    pub beat_in_bar: u32,
    pub tick_in_beat: u32,
    pub total_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoSigOverrideSpec {
    pub tempo: Option<TempoBpm>,
    pub time_signature: Option<TimeSignature>,
    pub transition_mode: TempoTransitionMode,
    pub signature_boundary_policy: SignatureBoundaryPolicy,
}

impl TempoSigOverrideSpec {
    pub fn none() -> Self {
        Self {
            tempo: None,
            time_signature: None,
            transition_mode: TempoTransitionMode::Instant,
            signature_boundary_policy: SignatureBoundaryPolicy::DeferToNextBar,
        }
    }

    pub fn validate(&self) -> Result<(), SceneTempoSigError> {
        match self.transition_mode {
            TempoTransitionMode::Instant => Ok(()),
            TempoTransitionMode::LinearRamp { beats }
            | TempoTransitionMode::ExponentialRamp { beats } => {
                if beats == 0 || beats > 64 {
                    return Err(SceneTempoSigError::InvalidRampBeats { beats });
                }
                Ok(())
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneLaunchDescriptor {
    pub scene_id: SceneId,
    pub label: String,
    pub quantization: LaunchQuantization,
    pub override_spec: TempoSigOverrideSpec,
    pub priority: u8,
}

impl SceneLaunchDescriptor {
    pub fn validate(&self) -> Result<(), SceneTempoSigError> {
        let trimmed = self.label.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 64 {
            return Err(SceneTempoSigError::InvalidSceneLabel);
        }
        match self.quantization {
            LaunchQuantization::Immediate => {}
            LaunchQuantization::Beat(count) => {
                if count == 0 || count > 32 {
                    return Err(SceneTempoSigError::InvalidQuantizationCount { count });
                }
            }
            LaunchQuantization::Bar(count) => {
                if count == 0 || count > 16 {
                    return Err(SceneTempoSigError::InvalidQuantizationCount { count });
                }
            }
            LaunchQuantization::Subdivision { denominator } => {
                if !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
                    return Err(SceneTempoSigError::InvalidDenominator { denominator });
                }
            }
        }
        self.override_spec.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SceneLaunchEngineConfig {
    pub ppq: u32,
    pub sample_rate_hz: u32,
    pub default_tempo: TempoBpm,
    pub default_signature: TimeSignature,
    pub conflict_policy: OverrideConflictPolicy,
    pub max_queue_depth: usize,
    pub max_audit_entries: usize,
}

impl SceneLaunchEngineConfig {
    pub fn validate(&self) -> Result<(), SceneTempoSigError> {
        if self.ppq < 24 || self.ppq > 9_600 {
            return Err(SceneTempoSigError::InvalidPpq { ppq: self.ppq });
        }
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(SceneTempoSigError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_queue_depth == 0 || self.max_queue_depth > 32 {
            return Err(SceneTempoSigError::InvalidQueueDepth {
                depth: self.max_queue_depth,
            });
        }
        if self.max_audit_entries == 0 || self.max_audit_entries > 512 {
            return Err(SceneTempoSigError::InvalidAuditLimit {
                limit: self.max_audit_entries,
            });
        }
        let _ = self.default_signature.ticks_per_bar(self.ppq)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingSceneSwitch {
    pub sequence_id: u64,
    pub scene_id: SceneId,
    pub origin: LaunchOrigin,
    pub requested_tick: u64,
    pub effective_tick: u64,
    pub signature_effective_tick: Option<u64>,
    pub target_tempo: Option<TempoBpm>,
    pub target_signature: Option<TimeSignature>,
    pub transition_mode: TempoTransitionMode,
    pub priority: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveRamp {
    pub start_tick: u64,
    pub end_tick: u64,
    pub from_tempo: TempoBpm,
    pub to_tempo: TempoBpm,
    pub mode: TempoTransitionMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditEventKind {
    Scheduled,
    Replaced,
    Queued,
    Rejected,
    TempoApplied,
    SignatureApplied,
    Cancelled,
    RampCompleted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub sequence_id: u64,
    pub tick: u64,
    pub scene_id: Option<SceneId>,
    pub kind: AuditEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvanceReport {
    pub from_tick: u64,
    pub to_tick: u64,
    pub applied_scene_ids: Vec<SceneId>,
    pub tempo_changed: bool,
    pub signature_changed: bool,
    pub active_tempo: TempoBpm,
    pub active_signature: TimeSignature,
    pub active_bar: u64,
    pub active_beat_in_bar: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EngineSnapshot {
    pub current_tick: u64,
    pub current_bar: u64,
    pub current_beat_in_bar: u32,
    pub active_scene_id: Option<SceneId>,
    pub current_tempo: TempoBpm,
    pub current_signature: TimeSignature,
    pub pending_count: usize,
    pub active_ramp: Option<ActiveRamp>,
    pub scene_count: usize,
    pub audit_count: usize,
    pub state_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneTempoSigError {
    InvalidSceneId,
    InvalidSceneLabel,
    TempoOutOfRange {
        milli_bpm: u32,
        min_milli_bpm: u32,
        max_milli_bpm: u32,
    },
    InvalidNumerator {
        numerator: u8,
    },
    InvalidDenominator {
        denominator: u8,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    SubdivisionNotDivisible {
        ppq: u32,
        denominator: u8,
    },
    InvalidQuantizationCount {
        count: u8,
    },
    InvalidRampBeats {
        beats: u16,
    },
    InvalidQueueDepth {
        depth: usize,
    },
    InvalidAuditLimit {
        limit: usize,
    },
    DuplicateScene {
        scene_id: u32,
    },
    SceneNotFound {
        scene_id: u32,
    },
    PendingSwitchConflict {
        existing_sequence_id: u64,
    },
    PendingQueueFull {
        limit: usize,
    },
    PendingSwitchNotFound {
        sequence_id: u64,
    },
    BackwardTickSeek {
        current_tick: u64,
        target_tick: u64,
    },
    NumericOverflow,
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for SceneTempoSigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSceneId => write!(f, "场景编号必须大于零"),
            Self::InvalidSceneLabel => write!(f, "场景标签不能为空且长度不能超过六十四个字符"),
            Self::TempoOutOfRange {
                milli_bpm,
                min_milli_bpm,
                max_milli_bpm,
            } => write!(
                f,
                "曲速毫拍值 {milli_bpm} 超出允许范围 [{min_milli_bpm}, {max_milli_bpm}]"
            ),
            Self::InvalidNumerator { numerator } => {
                write!(f, "拍号分子 {numerator} 无效，必须在 1 至 32 之间")
            }
            Self::InvalidDenominator { denominator } => {
                write!(
                    f,
                    "拍号分母 {denominator} 无效，必须为 1、2、4、8、16 或 32"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符分辨率 {ppq} 无效，必须在 24 至 9600 之间")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} 无效，必须在 8000 至 384000 之间"
                )
            }
            Self::SubdivisionNotDivisible { ppq, denominator } => {
                write!(f, "分辨率 {ppq} 无法整除分母 {denominator} 对应的节拍细分")
            }
            Self::InvalidQuantizationCount { count } => {
                write!(f, "量化周期数量 {count} 超出有效范围")
            }
            Self::InvalidRampBeats { beats } => {
                write!(f, "曲速渐变拍数 {beats} 无效，必须在 1 至 64 之间")
            }
            Self::InvalidQueueDepth { depth } => {
                write!(f, "待生效队列上限 {depth} 无效，必须在 1 至 32 之间")
            }
            Self::InvalidAuditLimit { limit } => {
                write!(f, "审计日志上限 {limit} 无效，必须在 1 至 512 之间")
            }
            Self::DuplicateScene { scene_id } => {
                write!(f, "场景编号 {scene_id} 已存在，不能重复注册")
            }
            Self::SceneNotFound { scene_id } => {
                write!(f, "未找到编号为 {scene_id} 的场景")
            }
            Self::PendingSwitchConflict {
                existing_sequence_id,
            } => write!(f, "当前已存在待生效场景切换序号 {existing_sequence_id}"),
            Self::PendingQueueFull { limit } => {
                write!(f, "待生效场景切换队列已满，上限为 {limit}")
            }
            Self::PendingSwitchNotFound { sequence_id } => {
                write!(f, "未找到序号为 {sequence_id} 的待生效场景切换")
            }
            Self::BackwardTickSeek {
                current_tick,
                target_tick,
            } => write!(
                f,
                "推进目标时钟 {target_tick} 不能小于当前时钟 {current_tick}"
            ),
            Self::NumericOverflow => write!(f, "节拍换算发生数值溢出"),
            Self::InvariantViolation { detail } => write!(f, "状态不变量校验失败：{detail}"),
        }
    }
}

impl std::error::Error for SceneTempoSigError {}

pub struct SceneLaunchEngine {
    config: SceneLaunchEngineConfig,
    scenes: BTreeMap<SceneId, SceneLaunchDescriptor>,
    pending: Vec<PendingSceneSwitch>,
    queued_scene_ids: BTreeSet<SceneId>,
    active_scene_id: Option<SceneId>,
    current_tick: u64,
    bar_anchor_tick: u64,
    bar_anchor_index: u64,
    current_tempo: TempoBpm,
    current_signature: TimeSignature,
    active_ramp: Option<ActiveRamp>,
    next_sequence_id: u64,
    audit_log: Vec<AuditRecord>,
}

impl SceneLaunchEngine {
    pub fn new(config: SceneLaunchEngineConfig) -> Result<Self, SceneTempoSigError> {
        config.validate()?;
        Ok(Self {
            config,
            scenes: BTreeMap::new(),
            pending: Vec::new(),
            queued_scene_ids: BTreeSet::new(),
            active_scene_id: None,
            current_tick: 0,
            bar_anchor_tick: 0,
            bar_anchor_index: 0,
            current_tempo: config.default_tempo,
            current_signature: config.default_signature,
            active_ramp: None,
            next_sequence_id: 1,
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> SceneLaunchEngineConfig {
        self.config
    }

    pub fn register_scene(
        &mut self,
        descriptor: SceneLaunchDescriptor,
    ) -> Result<(), SceneTempoSigError> {
        descriptor.validate()?;
        if let Some(sig) = descriptor.override_spec.time_signature {
            let _ = sig.ticks_per_bar(self.config.ppq)?;
        }
        if let LaunchQuantization::Subdivision { denominator } = descriptor.quantization {
            let raw = u64::from(self.config.ppq) * 4u64;
            if raw % u64::from(denominator) != 0 {
                return Err(SceneTempoSigError::SubdivisionNotDivisible {
                    ppq: self.config.ppq,
                    denominator,
                });
            }
        }
        if self.scenes.contains_key(&descriptor.scene_id) {
            return Err(SceneTempoSigError::DuplicateScene {
                scene_id: descriptor.scene_id.value(),
            });
        }
        self.scenes.insert(descriptor.scene_id, descriptor);
        Ok(())
    }

    pub fn unregister_scene(
        &mut self,
        scene_id: SceneId,
    ) -> Result<SceneLaunchDescriptor, SceneTempoSigError> {
        let removed = self
            .scenes
            .remove(&scene_id)
            .ok_or(SceneTempoSigError::SceneNotFound {
                scene_id: scene_id.value(),
            })?;
        self.pending.retain(|item| item.scene_id != scene_id);
        self.rebuild_queued_scene_ids();
        Ok(removed)
    }

    pub fn current_position(&self) -> TransportPosition {
        let delta = self.current_tick.saturating_sub(self.bar_anchor_tick);
        let ticks_per_beat = self
            .current_signature
            .ticks_per_beat(self.config.ppq)
            .unwrap_or(u64::from(self.config.ppq));
        let beats_per_bar = u64::from(self.current_signature.numerator());
        let ticks_per_bar = ticks_per_beat.saturating_mul(beats_per_bar).max(1);
        let bar_offset = delta / ticks_per_bar;
        let tick_in_bar = delta % ticks_per_bar;
        let beat_in_bar = (tick_in_bar / ticks_per_beat.max(1)) as u32;
        let tick_in_beat = (tick_in_bar % ticks_per_beat.max(1)) as u32;
        TransportPosition {
            bar: self.bar_anchor_index.saturating_add(bar_offset),
            beat_in_bar,
            tick_in_beat,
            total_ticks: self.current_tick,
        }
    }

    pub fn compute_launch_boundary(
        &self,
        quantization: LaunchQuantization,
    ) -> Result<u64, SceneTempoSigError> {
        let delta = self.current_tick.saturating_sub(self.bar_anchor_tick);
        let step = match quantization {
            LaunchQuantization::Immediate => return Ok(self.current_tick),
            LaunchQuantization::Beat(count) => {
                if count == 0 || count > 32 {
                    return Err(SceneTempoSigError::InvalidQuantizationCount { count });
                }
                self.current_signature
                    .ticks_per_beat(self.config.ppq)?
                    .checked_mul(u64::from(count))
                    .ok_or(SceneTempoSigError::NumericOverflow)?
            }
            LaunchQuantization::Subdivision { denominator } => {
                if !matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32) {
                    return Err(SceneTempoSigError::InvalidDenominator { denominator });
                }
                let raw = u64::from(self.config.ppq) * 4u64;
                let denom = u64::from(denominator);
                if raw % denom != 0 {
                    return Err(SceneTempoSigError::SubdivisionNotDivisible {
                        ppq: self.config.ppq,
                        denominator,
                    });
                }
                raw / denom
            }
            LaunchQuantization::Bar(count) => {
                if count == 0 || count > 16 {
                    return Err(SceneTempoSigError::InvalidQuantizationCount { count });
                }
                self.current_signature
                    .ticks_per_bar(self.config.ppq)?
                    .checked_mul(u64::from(count))
                    .ok_or(SceneTempoSigError::NumericOverflow)?
            }
        };
        let remainder = delta % step;
        let advance = if remainder == 0 { 0 } else { step - remainder };
        self.current_tick
            .checked_add(advance)
            .ok_or(SceneTempoSigError::NumericOverflow)
    }

    pub fn compute_signature_boundary(
        &self,
        launch_tick: u64,
        policy: SignatureBoundaryPolicy,
    ) -> Result<u64, SceneTempoSigError> {
        let ticks_per_bar = self.current_signature.ticks_per_bar(self.config.ppq)?;
        let delta = launch_tick.saturating_sub(self.bar_anchor_tick);
        let remainder = delta % ticks_per_bar;
        match policy {
            SignatureBoundaryPolicy::CutAtQuantizationBoundary => Ok(launch_tick),
            SignatureBoundaryPolicy::DeferToNextBar
            | SignatureBoundaryPolicy::WaitForDownbeatOnly => {
                if remainder == 0 {
                    Ok(launch_tick)
                } else {
                    launch_tick
                        .checked_add(ticks_per_bar - remainder)
                        .ok_or(SceneTempoSigError::NumericOverflow)
                }
            }
        }
    }

    pub fn trigger_scene(
        &mut self,
        scene_id: SceneId,
        origin: LaunchOrigin,
    ) -> Result<PendingSceneSwitch, SceneTempoSigError> {
        let descriptor = self
            .scenes
            .get(&scene_id)
            .ok_or(SceneTempoSigError::SceneNotFound {
                scene_id: scene_id.value(),
            })?
            .clone();

        if let Some(existing) = self.pending.first() {
            match self.config.conflict_policy {
                OverrideConflictPolicy::Reject => {
                    let seq = existing.sequence_id;
                    self.push_audit(
                        seq,
                        Some(scene_id),
                        AuditEventKind::Rejected,
                        String::from("存在待生效切换，按策略拒绝新触发"),
                    );
                    return Err(SceneTempoSigError::PendingSwitchConflict {
                        existing_sequence_id: seq,
                    });
                }
                OverrideConflictPolicy::ReplacePending => {
                    self.pending.clear();
                    self.queued_scene_ids.clear();
                }
                OverrideConflictPolicy::QueueAfterCurrent => {
                    if self.pending.len() >= self.config.max_queue_depth {
                        return Err(SceneTempoSigError::PendingQueueFull {
                            limit: self.config.max_queue_depth,
                        });
                    }
                }
            }
        }

        let base_tick = self.compute_launch_boundary(descriptor.quantization)?;
        let effective_tick = match self.config.conflict_policy {
            OverrideConflictPolicy::QueueAfterCurrent => {
                if let Some(last) = self.pending.last() {
                    let min_after = last
                        .signature_effective_tick
                        .unwrap_or(last.effective_tick)
                        .max(last.effective_tick);
                    base_tick.max(min_after)
                } else {
                    base_tick
                }
            }
            OverrideConflictPolicy::Reject | OverrideConflictPolicy::ReplacePending => base_tick,
        };

        let signature_effective_tick = if descriptor.override_spec.time_signature.is_some() {
            Some(self.compute_signature_boundary(
                effective_tick,
                descriptor.override_spec.signature_boundary_policy,
            )?)
        } else {
            None
        };

        let sequence_id = self.next_sequence_id;
        self.next_sequence_id = self.next_sequence_id.saturating_add(1);

        let entry = PendingSceneSwitch {
            sequence_id,
            scene_id,
            origin,
            requested_tick: self.current_tick,
            effective_tick,
            signature_effective_tick,
            target_tempo: descriptor.override_spec.tempo,
            target_signature: descriptor.override_spec.time_signature,
            transition_mode: descriptor.override_spec.transition_mode,
            priority: descriptor.priority,
        };

        let kind = match self.config.conflict_policy {
            OverrideConflictPolicy::ReplacePending if !self.audit_log.is_empty() => {
                AuditEventKind::Replaced
            }
            OverrideConflictPolicy::QueueAfterCurrent if !self.pending.is_empty() => {
                AuditEventKind::Queued
            }
            _ => AuditEventKind::Scheduled,
        };

        self.pending.push(entry.clone());
        self.sort_pending();
        self.rebuild_queued_scene_ids();
        self.push_audit(
            sequence_id,
            Some(scene_id),
            kind,
            format!("计划于时钟 {effective_tick} 触发场景 {}", scene_id.value()),
        );
        Ok(entry)
    }

    pub fn cancel_pending(&mut self, sequence_id: u64) -> Result<(), SceneTempoSigError> {
        let Some(pos) = self
            .pending
            .iter()
            .position(|item| item.sequence_id == sequence_id)
        else {
            return Err(SceneTempoSigError::PendingSwitchNotFound { sequence_id });
        };
        let removed = self.pending.remove(pos);
        self.rebuild_queued_scene_ids();
        self.push_audit(
            sequence_id,
            Some(removed.scene_id),
            AuditEventKind::Cancelled,
            String::from("已取消待生效场景切换"),
        );
        Ok(())
    }

    pub fn clear_pending(&mut self) -> usize {
        let count = self.pending.len();
        self.pending.clear();
        self.queued_scene_ids.clear();
        count
    }

    pub fn tempo_at_tick(&self, tick: u64) -> TempoBpm {
        let Some(ramp) = self.active_ramp else {
            return self.current_tempo;
        };
        if tick <= ramp.start_tick {
            return ramp.from_tempo;
        }
        if tick >= ramp.end_tick || ramp.end_tick <= ramp.start_tick {
            return ramp.to_tempo;
        }
        let span = (ramp.end_tick - ramp.start_tick) as f64;
        let progress = ((tick - ramp.start_tick) as f64 / span).clamp(0.0, 1.0);
        let from_f = f64::from(ramp.from_tempo.as_millis());
        let to_f = f64::from(ramp.to_tempo.as_millis());
        let interpolated = match ramp.mode {
            TempoTransitionMode::Instant => to_f,
            TempoTransitionMode::LinearRamp { .. } => from_f + (to_f - from_f) * progress,
            TempoTransitionMode::ExponentialRamp { .. } => from_f * (to_f / from_f).powf(progress),
        };
        let rounded = interpolated.round().clamp(
            f64::from(TempoBpm::min_milli_bpm()),
            f64::from(TempoBpm::max_milli_bpm()),
        ) as u32;
        TempoBpm { milli_bpm: rounded }
    }

    pub fn advance_to_tick(
        &mut self,
        target_tick: u64,
    ) -> Result<AdvanceReport, SceneTempoSigError> {
        if target_tick < self.current_tick {
            return Err(SceneTempoSigError::BackwardTickSeek {
                current_tick: self.current_tick,
                target_tick,
            });
        }
        let from_tick = self.current_tick;
        let mut applied_scene_ids = Vec::new();
        let mut tempo_changed = false;
        let mut signature_changed = false;

        loop {
            let next_event_tick = self.next_due_tick(target_tick);
            let Some(event_tick) = next_event_tick else {
                break;
            };
            self.current_tick = event_tick;
            if let Some(ramp) = self.active_ramp
                && event_tick >= ramp.end_tick
            {
                self.current_tempo = ramp.to_tempo;
                self.active_ramp = None;
                self.push_audit(
                    0,
                    self.active_scene_id,
                    AuditEventKind::RampCompleted,
                    format!(
                        "曲速渐变完成，当前毫拍值 {}",
                        self.current_tempo.as_millis()
                    ),
                );
            }

            let mut idx = 0usize;
            while idx < self.pending.len() {
                let mut remove = false;
                let item = self.pending[idx].clone();

                if item.effective_tick == event_tick && self.active_scene_id != Some(item.scene_id)
                {
                    self.active_scene_id = Some(item.scene_id);
                    applied_scene_ids.push(item.scene_id);
                }

                let mut tempo_pending = item.target_tempo.is_some();
                if let Some(target_tempo) = item.target_tempo
                    && item.effective_tick == event_tick
                {
                    tempo_pending = false;
                    if target_tempo != self.current_tempo {
                        match item.transition_mode {
                            TempoTransitionMode::Instant => {
                                self.current_tempo = target_tempo;
                                self.active_ramp = None;
                                tempo_changed = true;
                            }
                            TempoTransitionMode::LinearRamp { beats }
                            | TempoTransitionMode::ExponentialRamp { beats } => {
                                let per_beat =
                                    self.current_signature.ticks_per_beat(self.config.ppq)?;
                                let duration = per_beat
                                    .checked_mul(u64::from(beats))
                                    .ok_or(SceneTempoSigError::NumericOverflow)?;
                                let end_tick = event_tick
                                    .checked_add(duration)
                                    .ok_or(SceneTempoSigError::NumericOverflow)?;
                                self.active_ramp = Some(ActiveRamp {
                                    start_tick: event_tick,
                                    end_tick,
                                    from_tempo: self.current_tempo,
                                    to_tempo: target_tempo,
                                    mode: item.transition_mode,
                                });
                                tempo_changed = true;
                            }
                        }
                        self.push_audit(
                            item.sequence_id,
                            Some(item.scene_id),
                            AuditEventKind::TempoApplied,
                            format!("应用目标曲速毫拍值 {}", target_tempo.as_millis()),
                        );
                    }
                } else if item.effective_tick < event_tick {
                    tempo_pending = false;
                }

                let mut sig_pending = item.target_signature.is_some();
                if let (Some(target_sig), Some(sig_tick)) =
                    (item.target_signature, item.signature_effective_tick)
                {
                    if sig_tick == event_tick {
                        sig_pending = false;
                        if target_sig != self.current_signature {
                            let pos = self.current_position();
                            let next_bar_index = if pos.beat_in_bar == 0 && pos.tick_in_beat == 0 {
                                pos.bar
                            } else {
                                pos.bar.saturating_add(1)
                            };
                            self.current_signature = target_sig;
                            self.bar_anchor_tick = event_tick;
                            self.bar_anchor_index = next_bar_index;
                            signature_changed = true;
                            self.push_audit(
                                item.sequence_id,
                                Some(item.scene_id),
                                AuditEventKind::SignatureApplied,
                                format!(
                                    "应用目标拍号 {}/{}",
                                    target_sig.numerator(),
                                    target_sig.denominator()
                                ),
                            );
                        }
                    } else if sig_tick < event_tick {
                        sig_pending = false;
                    }
                }

                if !tempo_pending {
                    self.pending[idx].target_tempo = None;
                }
                if !sig_pending {
                    self.pending[idx].target_signature = None;
                    self.pending[idx].signature_effective_tick = None;
                }
                if !tempo_pending && !sig_pending && item.effective_tick <= event_tick {
                    remove = true;
                } else if !tempo_pending
                    && sig_pending
                    && let Some(sig_tick) = self.pending[idx].signature_effective_tick
                    && sig_tick > event_tick
                {
                    self.pending[idx].effective_tick = sig_tick;
                }

                if remove {
                    self.pending.remove(idx);
                } else {
                    idx += 1;
                }
            }
            self.rebuild_queued_scene_ids();
        }

        self.current_tick = target_tick;
        if let Some(ramp) = self.active_ramp {
            if target_tick >= ramp.end_tick {
                self.current_tempo = ramp.to_tempo;
                self.active_ramp = None;
                self.push_audit(
                    0,
                    self.active_scene_id,
                    AuditEventKind::RampCompleted,
                    format!(
                        "曲速渐变完成，当前毫拍值 {}",
                        self.current_tempo.as_millis()
                    ),
                );
            } else {
                self.current_tempo = self.tempo_at_tick(target_tick);
            }
        }

        let pos = self.current_position();
        Ok(AdvanceReport {
            from_tick,
            to_tick: target_tick,
            applied_scene_ids,
            tempo_changed,
            signature_changed,
            active_tempo: self.current_tempo,
            active_signature: self.current_signature,
            active_bar: pos.bar,
            active_beat_in_bar: pos.beat_in_bar,
        })
    }

    pub fn pending_switches(&self) -> Vec<PendingSceneSwitch> {
        self.pending.clone()
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit_log
    }

    pub fn snapshot(&self) -> EngineSnapshot {
        let pos = self.current_position();
        EngineSnapshot {
            current_tick: self.current_tick,
            current_bar: pos.bar,
            current_beat_in_bar: pos.beat_in_bar,
            active_scene_id: self.active_scene_id,
            current_tempo: self.current_tempo,
            current_signature: self.current_signature,
            pending_count: self.pending.len(),
            active_ramp: self.active_ramp,
            scene_count: self.scenes.len(),
            audit_count: self.audit_log.len(),
            state_fingerprint: self.compute_fingerprint(),
        }
    }

    pub fn verify_invariants(&self) -> Result<(), SceneTempoSigError> {
        self.config.validate()?;
        if self.pending.len() > self.config.max_queue_depth
            && self.config.conflict_policy == OverrideConflictPolicy::QueueAfterCurrent
        {
            return Err(SceneTempoSigError::InvariantViolation {
                detail: String::from("待生效队列长度超出配置上限"),
            });
        }
        if self.bar_anchor_tick > self.current_tick {
            return Err(SceneTempoSigError::InvariantViolation {
                detail: String::from("小节锚点时钟不能大于当前时钟"),
            });
        }
        if self.audit_log.len() > self.config.max_audit_entries {
            return Err(SceneTempoSigError::InvariantViolation {
                detail: String::from("审计日志数量超出配置上限"),
            });
        }
        for item in &self.pending {
            if item.effective_tick < self.current_tick {
                return Err(SceneTempoSigError::InvariantViolation {
                    detail: String::from("待生效切换的生效时钟落后于当前时钟"),
                });
            }
            if let Some(sig_tick) = item.signature_effective_tick
                && sig_tick < item.effective_tick
            {
                return Err(SceneTempoSigError::InvariantViolation {
                    detail: String::from("拍号生效时钟不能早于场景触发时钟"),
                });
            }
        }
        if let Some(ramp) = self.active_ramp
            && ramp.end_tick <= ramp.start_tick
        {
            return Err(SceneTempoSigError::InvariantViolation {
                detail: String::from("曲速渐变结束时钟必须大于开始时钟"),
            });
        }
        Ok(())
    }

    fn next_due_tick(&self, target_tick: u64) -> Option<u64> {
        let mut best: Option<u64> = None;
        if let Some(ramp) = self.active_ramp
            && ramp.end_tick >= self.current_tick
            && ramp.end_tick <= target_tick
        {
            best = Some(ramp.end_tick);
        }
        for item in &self.pending {
            if item.effective_tick >= self.current_tick && item.effective_tick <= target_tick {
                best = Some(best.map_or(item.effective_tick, |b| b.min(item.effective_tick)));
            }
            if let Some(sig_tick) = item.signature_effective_tick
                && sig_tick >= self.current_tick
                && sig_tick <= target_tick
            {
                best = Some(best.map_or(sig_tick, |b| b.min(sig_tick)));
            }
        }
        best
    }

    fn sort_pending(&mut self) {
        self.pending
            .sort_by_key(|item| (item.effective_tick, item.sequence_id));
    }

    fn rebuild_queued_scene_ids(&mut self) {
        self.queued_scene_ids.clear();
        for item in &self.pending {
            self.queued_scene_ids.insert(item.scene_id);
        }
    }

    fn push_audit(
        &mut self,
        sequence_id: u64,
        scene_id: Option<SceneId>,
        kind: AuditEventKind,
        detail: String,
    ) {
        if self.audit_log.len() >= self.config.max_audit_entries {
            self.audit_log.remove(0);
        }
        self.audit_log.push(AuditRecord {
            sequence_id,
            tick: self.current_tick,
            scene_id,
            kind,
            detail,
        });
    }

    fn compute_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let feed = |h: &mut u64, value: u64| {
            for byte in value.to_le_bytes() {
                *h ^= u64::from(byte);
                *h = h.wrapping_mul(0x100000001b3);
            }
        };
        feed(&mut hash, self.current_tick);
        feed(&mut hash, self.bar_anchor_tick);
        feed(&mut hash, self.bar_anchor_index);
        feed(&mut hash, u64::from(self.current_tempo.as_millis()));
        feed(&mut hash, u64::from(self.current_signature.numerator()));
        feed(&mut hash, u64::from(self.current_signature.denominator()));
        feed(
            &mut hash,
            self.active_scene_id.map_or(0, |id| u64::from(id.value())),
        );
        feed(&mut hash, self.pending.len() as u64);
        for item in &self.pending {
            feed(&mut hash, item.sequence_id);
            feed(&mut hash, item.effective_tick);
            feed(&mut hash, item.signature_effective_tick.unwrap_or(0));
        }
        hash
    }
}

#[cfg(test)]
mod tests;
