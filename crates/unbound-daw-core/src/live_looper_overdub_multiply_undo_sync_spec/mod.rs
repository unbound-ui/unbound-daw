use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LooperTrackId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LoopLayerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PendingActionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuantizeMode {
    Immediate,
    NextBeat,
    NextHalfBar,
    NextBar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopLayerKind {
    BaseRecord,
    Overdub,
    MultiplyExtension,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerStatus {
    Active,
    Muted,
    Undone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoScope {
    TrackOnly,
    AllSyncedTracks,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooperTimingSpec {
    pub sample_rate_hz: u32,
    pub bpm_milli: u32,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
    pub ticks_per_beat: u32,
}

impl LooperTimingSpec {
    pub fn new(
        sample_rate_hz: u32,
        bpm_milli: u32,
        beats_per_bar: u8,
        beat_unit: u8,
        ticks_per_beat: u32,
    ) -> Result<Self, LooperSyncError> {
        let spec = Self {
            sample_rate_hz,
            bpm_milli,
            beats_per_bar,
            beat_unit,
            ticks_per_beat,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), LooperSyncError> {
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 384_000 {
            return Err(LooperSyncError::InvalidTiming(format!(
                "采样率 {} Hz 超出允许范围（8000..=384000 Hz）",
                self.sample_rate_hz
            )));
        }
        if self.bpm_milli < 20_000 || self.bpm_milli > 400_000 {
            return Err(LooperSyncError::InvalidTiming(format!(
                "速度 {} milli-BPM 超出允许范围（20000..=400000）",
                self.bpm_milli
            )));
        }
        if self.beats_per_bar == 0 || self.beats_per_bar > 32 {
            return Err(LooperSyncError::InvalidTiming(format!(
                "每小节拍数 {} 无效（允许 1..=32）",
                self.beats_per_bar
            )));
        }
        if !matches!(self.beat_unit, 2 | 4 | 8 | 16) {
            return Err(LooperSyncError::InvalidTiming(format!(
                "拍号分母 {} 无效（仅支持 2、4、8、16）",
                self.beat_unit
            )));
        }
        if self.ticks_per_beat == 0 || self.ticks_per_beat > 15_360 {
            return Err(LooperSyncError::InvalidTiming(format!(
                "每拍细分 tick 数 {} 无效（允许 1..=15360）",
                self.ticks_per_beat
            )));
        }
        Ok(())
    }

    pub fn frames_per_beat(&self) -> u64 {
        let numerator = u64::from(self.sample_rate_hz) * 60_000;
        let denominator = u64::from(self.bpm_milli).max(1);
        (numerator / denominator).max(1)
    }

    pub fn frames_per_bar(&self) -> u64 {
        self.frames_per_beat() * u64::from(self.beats_per_bar)
    }

    pub fn frames_per_half_bar(&self) -> u64 {
        let bar = self.frames_per_bar();
        (bar / 2).max(self.frames_per_beat())
    }

    pub fn snap_frame(&self, current_frame: u64, mode: QuantizeMode) -> u64 {
        let quantum = match mode {
            QuantizeMode::Immediate => return current_frame,
            QuantizeMode::NextBeat => self.frames_per_beat(),
            QuantizeMode::NextHalfBar => self.frames_per_half_bar(),
            QuantizeMode::NextBar => self.frames_per_bar(),
        };
        if quantum == 0 {
            return current_frame;
        }
        let remainder = current_frame % quantum;
        if remainder == 0 {
            current_frame
        } else {
            current_frame.saturating_add(quantum - remainder)
        }
    }

    pub fn bar_index_of(&self, frame: u64) -> u64 {
        let bar = self.frames_per_bar().max(1);
        frame / bar
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverdubBlendPolicy {
    pub feedback_permille: u16,
    pub input_gain_permille: u16,
    pub max_peak_permille: u16,
}

impl OverdubBlendPolicy {
    pub fn balanced() -> Self {
        Self {
            feedback_permille: 850,
            input_gain_permille: 900,
            max_peak_permille: 980,
        }
    }

    pub fn validate(&self) -> Result<(), LooperSyncError> {
        if self.feedback_permille > 1_000 {
            return Err(LooperSyncError::InvalidBlendPolicy(format!(
                "反馈衰减系数 {}‰ 超出上限 1000‰",
                self.feedback_permille
            )));
        }
        if self.input_gain_permille > 2_000 {
            return Err(LooperSyncError::InvalidBlendPolicy(format!(
                "输入叠录增益 {}‰ 超出上限 2000‰",
                self.input_gain_permille
            )));
        }
        if self.max_peak_permille == 0 || self.max_peak_permille > 1_000 {
            return Err(LooperSyncError::InvalidBlendPolicy(format!(
                "安全峰值阈值 {}‰ 无效（允许 1..=1000‰）",
                self.max_peak_permille
            )));
        }
        Ok(())
    }

    pub fn project_peak_after_pass(
        &self,
        current_peak_permille: u16,
        new_input_permille: u16,
    ) -> u16 {
        let decayed =
            (u32::from(current_peak_permille) * u32::from(self.feedback_permille)) / 1_000;
        let injected =
            (u32::from(new_input_permille) * u32::from(self.input_gain_permille)) / 1_000;
        let combined = decayed.saturating_add(injected);
        combined.min(u32::from(u16::MAX)) as u16
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopLayerRecord {
    pub layer_id: LoopLayerId,
    pub track_id: LooperTrackId,
    pub kind: LoopLayerKind,
    pub status: LayerStatus,
    pub committed_frame: u64,
    pub bar_span: u32,
    pub blend_policy: OverdubBlendPolicy,
    pub peak_permille: u16,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooperTrackSpec {
    pub track_id: LooperTrackId,
    pub base_bars: u32,
    pub base_length_frames: u64,
    pub cycle_factor: u32,
    pub current_length_frames: u64,
    pub sync_locked: bool,
    pub overdub_armed: bool,
    pub active_blend_policy: OverdubBlendPolicy,
    pub estimated_peak_permille: u16,
    pub layers: Vec<LoopLayerRecord>,
    pub undo_stack: Vec<UndoEntry>,
    pub redo_stack: Vec<UndoEntry>,
}

impl LooperTrackSpec {
    pub fn active_layer_count(&self) -> usize {
        self.layers
            .iter()
            .filter(|layer| layer.status == LayerStatus::Active)
            .count()
    }

    pub fn effective_bars(&self) -> u32 {
        self.base_bars.saturating_mul(self.cycle_factor)
    }

    pub fn phase_in_loop(&self, frame: u64) -> u64 {
        let len = self.current_length_frames.max(1);
        frame % len
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UndoEntry {
    CommitOverdub {
        layer_id: LoopLayerId,
        previous_peak_permille: u16,
        new_peak_permille: u16,
    },
    ApplyMultiply {
        previous_factor: u32,
        new_factor: u32,
        extension_layer_id: LoopLayerId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingActionKind {
    CommitOverdub {
        track_id: LooperTrackId,
        blend_policy: OverdubBlendPolicy,
        input_peak_permille: u16,
        label: String,
    },
    ApplyMultiply {
        track_id: LooperTrackId,
        target_factor: u32,
        label: String,
    },
    Undo {
        track_id: LooperTrackId,
        scope: UndoScope,
    },
    Redo {
        track_id: LooperTrackId,
        scope: UndoScope,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingQuantizedAction {
    pub action_id: PendingActionId,
    pub requested_frame: u64,
    pub due_frame: u64,
    pub quantize_mode: QuantizeMode,
    pub kind: PendingActionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppliedLooperEvent {
    OverdubCommitted {
        track_id: LooperTrackId,
        layer_id: LoopLayerId,
        applied_frame: u64,
        estimated_peak_permille: u16,
        headroom_warning: bool,
    },
    MultiplyApplied {
        track_id: LooperTrackId,
        layer_id: LoopLayerId,
        applied_frame: u64,
        previous_factor: u32,
        new_factor: u32,
        new_length_frames: u64,
    },
    UndoExecuted {
        track_id: LooperTrackId,
        applied_frame: u64,
        reverted_description: String,
    },
    RedoExecuted {
        track_id: LooperTrackId,
        applied_frame: u64,
        restored_description: String,
    },
    ActionSkipped {
        action_id: PendingActionId,
        applied_frame: u64,
        reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooperDiagnostic {
    pub severity: DiagnosticSeverity,
    pub track_id: Option<LooperTrackId>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooperSyncConfig {
    pub max_layers_per_track: usize,
    pub max_multiply_factor: u32,
    pub max_undo_depth: usize,
    pub max_pending_actions: usize,
}

impl Default for LooperSyncConfig {
    fn default() -> Self {
        Self {
            max_layers_per_track: 16,
            max_multiply_factor: 16,
            max_undo_depth: 64,
            max_pending_actions: 32,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LooperSyncError {
    InvalidTiming(String),
    InvalidBlendPolicy(String),
    TrackAlreadyExists(LooperTrackId),
    TrackNotFound(LooperTrackId),
    InvalidBaseBars(u32),
    InvalidMultiplyFactor {
        requested: u32,
        max_allowed: u32,
    },
    LayerLimitReached {
        track_id: LooperTrackId,
        limit: usize,
    },
    PendingQueueFull {
        limit: usize,
    },
    PendingActionNotFound(PendingActionId),
    UndoStackEmpty(LooperTrackId),
    RedoStackEmpty(LooperTrackId),
}

impl fmt::Display for LooperSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTiming(msg) => write!(f, "时间规范无效：{}", msg),
            Self::InvalidBlendPolicy(msg) => write!(f, "叠录混合策略无效：{}", msg),
            Self::TrackAlreadyExists(id) => write!(f, "循环轨道 {} 已存在", id.0),
            Self::TrackNotFound(id) => write!(f, "未找到循环轨道 {}", id.0),
            Self::InvalidBaseBars(bars) => {
                write!(f, "基础循环小节数 {} 无效（必须大于 0）", bars)
            }
            Self::InvalidMultiplyFactor {
                requested,
                max_allowed,
            } => write!(
                f,
                "倍增系数 {} 无效（允许范围 1..={}）",
                requested, max_allowed
            ),
            Self::LayerLimitReached { track_id, limit } => {
                write!(
                    f,
                    "循环轨道 {} 已达到最大叠录层数上限 {}",
                    track_id.0, limit
                )
            }
            Self::PendingQueueFull { limit } => {
                write!(f, "量化待执行队列已满（上限 {} 条）", limit)
            }
            Self::PendingActionNotFound(id) => {
                write!(f, "未找到待执行的量化动作 {}", id.0)
            }
            Self::UndoStackEmpty(id) => write!(f, "循环轨道 {} 没有可撤销的历史记录", id.0),
            Self::RedoStackEmpty(id) => write!(f, "循环轨道 {} 没有可重做的历史记录", id.0),
        }
    }
}

impl std::error::Error for LooperSyncError {}

#[derive(Debug, Clone)]
pub struct LooperSyncSpec {
    timing: LooperTimingSpec,
    config: LooperSyncConfig,
    tracks: BTreeMap<LooperTrackId, LooperTrackSpec>,
    pending: BTreeMap<(u64, PendingActionId), PendingQuantizedAction>,
    next_layer_id: u64,
    next_action_id: u64,
    current_frame: u64,
}

impl LooperSyncSpec {
    pub fn new(
        timing: LooperTimingSpec,
        config: LooperSyncConfig,
    ) -> Result<Self, LooperSyncError> {
        timing.validate()?;
        Ok(Self {
            timing,
            config,
            tracks: BTreeMap::new(),
            pending: BTreeMap::new(),
            next_layer_id: 1,
            next_action_id: 1,
            current_frame: 0,
        })
    }

    pub fn timing(&self) -> &LooperTimingSpec {
        &self.timing
    }

    pub fn config(&self) -> &LooperSyncConfig {
        &self.config
    }

    pub fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn track(&self, track_id: LooperTrackId) -> Option<&LooperTrackSpec> {
        self.tracks.get(&track_id)
    }

    pub fn track_ids(&self) -> BTreeSet<LooperTrackId> {
        self.tracks.keys().copied().collect()
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn register_track(
        &mut self,
        track_id: LooperTrackId,
        base_bars: u32,
        sync_locked: bool,
        blend_policy: OverdubBlendPolicy,
    ) -> Result<LoopLayerId, LooperSyncError> {
        if self.tracks.contains_key(&track_id) {
            return Err(LooperSyncError::TrackAlreadyExists(track_id));
        }
        if base_bars == 0 {
            return Err(LooperSyncError::InvalidBaseBars(base_bars));
        }
        blend_policy.validate()?;

        let base_length_frames = self
            .timing
            .frames_per_bar()
            .saturating_mul(u64::from(base_bars));
        let base_layer_id = self.alloc_layer_id();
        let base_layer = LoopLayerRecord {
            layer_id: base_layer_id,
            track_id,
            kind: LoopLayerKind::BaseRecord,
            status: LayerStatus::Active,
            committed_frame: self.current_frame,
            bar_span: base_bars,
            blend_policy,
            peak_permille: 600,
            label: "基础循环层".to_string(),
        };

        let track = LooperTrackSpec {
            track_id,
            base_bars,
            base_length_frames,
            cycle_factor: 1,
            current_length_frames: base_length_frames,
            sync_locked,
            overdub_armed: false,
            active_blend_policy: blend_policy,
            estimated_peak_permille: 600,
            layers: vec![base_layer],
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        };

        self.tracks.insert(track_id, track);
        Ok(base_layer_id)
    }

    pub fn schedule_overdub_commit(
        &mut self,
        track_id: LooperTrackId,
        requested_frame: u64,
        quantize_mode: QuantizeMode,
        blend_policy: OverdubBlendPolicy,
        input_peak_permille: u16,
        label: String,
    ) -> Result<PendingActionId, LooperSyncError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(LooperSyncError::TrackNotFound(track_id))?;
        blend_policy.validate()?;
        if track.active_layer_count() >= self.config.max_layers_per_track {
            return Err(LooperSyncError::LayerLimitReached {
                track_id,
                limit: self.config.max_layers_per_track,
            });
        }
        self.enqueue_action(
            requested_frame,
            quantize_mode,
            PendingActionKind::CommitOverdub {
                track_id,
                blend_policy,
                input_peak_permille,
                label,
            },
        )
    }

    pub fn schedule_multiply(
        &mut self,
        track_id: LooperTrackId,
        requested_frame: u64,
        quantize_mode: QuantizeMode,
        target_factor: u32,
        label: String,
    ) -> Result<PendingActionId, LooperSyncError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(LooperSyncError::TrackNotFound(track_id));
        }
        if target_factor == 0 || target_factor > self.config.max_multiply_factor {
            return Err(LooperSyncError::InvalidMultiplyFactor {
                requested: target_factor,
                max_allowed: self.config.max_multiply_factor,
            });
        }
        self.enqueue_action(
            requested_frame,
            quantize_mode,
            PendingActionKind::ApplyMultiply {
                track_id,
                target_factor,
                label,
            },
        )
    }

    pub fn schedule_undo(
        &mut self,
        track_id: LooperTrackId,
        requested_frame: u64,
        quantize_mode: QuantizeMode,
        scope: UndoScope,
    ) -> Result<PendingActionId, LooperSyncError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(LooperSyncError::TrackNotFound(track_id))?;
        if track.undo_stack.is_empty() {
            return Err(LooperSyncError::UndoStackEmpty(track_id));
        }
        self.enqueue_action(
            requested_frame,
            quantize_mode,
            PendingActionKind::Undo { track_id, scope },
        )
    }

    pub fn schedule_redo(
        &mut self,
        track_id: LooperTrackId,
        requested_frame: u64,
        quantize_mode: QuantizeMode,
        scope: UndoScope,
    ) -> Result<PendingActionId, LooperSyncError> {
        let track = self
            .tracks
            .get(&track_id)
            .ok_or(LooperSyncError::TrackNotFound(track_id))?;
        if track.redo_stack.is_empty() {
            return Err(LooperSyncError::RedoStackEmpty(track_id));
        }
        self.enqueue_action(
            requested_frame,
            quantize_mode,
            PendingActionKind::Redo { track_id, scope },
        )
    }

    pub fn cancel_pending(&mut self, action_id: PendingActionId) -> Result<(), LooperSyncError> {
        let target_key = self
            .pending
            .iter()
            .find(|(_, action)| action.action_id == action_id)
            .map(|(key, _)| *key);
        match target_key {
            Some(key) => {
                self.pending.remove(&key);
                Ok(())
            }
            None => Err(LooperSyncError::PendingActionNotFound(action_id)),
        }
    }

    pub fn advance_to_frame(&mut self, target_frame: u64) -> Vec<AppliedLooperEvent> {
        if target_frame > self.current_frame {
            self.current_frame = target_frame;
        }
        let due_keys: Vec<(u64, PendingActionId)> = self
            .pending
            .keys()
            .take_while(|(due_frame, _)| *due_frame <= self.current_frame)
            .copied()
            .collect();

        let mut events = Vec::new();
        for key in due_keys {
            if let Some(action) = self.pending.remove(&key) {
                let applied = self.apply_action(action);
                events.extend(applied);
            }
        }
        events
    }

    pub fn verify_invariants(&self) -> Vec<LooperDiagnostic> {
        let mut diagnostics = Vec::new();
        let bar_frames = self.timing.frames_per_bar();

        for (track_id, track) in &self.tracks {
            if track.base_length_frames != bar_frames.saturating_mul(u64::from(track.base_bars)) {
                diagnostics.push(LooperDiagnostic {
                    severity: DiagnosticSeverity::Error,
                    track_id: Some(*track_id),
                    message: "基础循环长度与小节时间规范不一致".to_string(),
                });
            }
            if track.current_length_frames
                != track
                    .base_length_frames
                    .saturating_mul(u64::from(track.cycle_factor))
            {
                diagnostics.push(LooperDiagnostic {
                    severity: DiagnosticSeverity::Error,
                    track_id: Some(*track_id),
                    message: "当前循环长度不是基础长度的整数倍".to_string(),
                });
            }
            if track.active_layer_count() > self.config.max_layers_per_track {
                diagnostics.push(LooperDiagnostic {
                    severity: DiagnosticSeverity::Error,
                    track_id: Some(*track_id),
                    message: format!(
                        "活跃叠录层数 {} 超过上限 {}",
                        track.active_layer_count(),
                        self.config.max_layers_per_track
                    ),
                });
            }
            if track.estimated_peak_permille > track.active_blend_policy.max_peak_permille {
                diagnostics.push(LooperDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    track_id: Some(*track_id),
                    message: format!(
                        "预估叠加峰值 {}‰ 高于安全阈值 {}‰，建议降低反馈衰减或执行撤销",
                        track.estimated_peak_permille, track.active_blend_policy.max_peak_permille
                    ),
                });
            }
            if track.undo_stack.len() > self.config.max_undo_depth {
                diagnostics.push(LooperDiagnostic {
                    severity: DiagnosticSeverity::Warning,
                    track_id: Some(*track_id),
                    message: format!(
                        "撤销栈深度 {} 超过建议上限 {}",
                        track.undo_stack.len(),
                        self.config.max_undo_depth
                    ),
                });
            }
        }

        if diagnostics.is_empty() {
            diagnostics.push(LooperDiagnostic {
                severity: DiagnosticSeverity::Info,
                track_id: None,
                message: "所有循环轨道同步、倍增对齐与叠录上限不变量均通过校验".to_string(),
            });
        }

        diagnostics
    }

    fn enqueue_action(
        &mut self,
        requested_frame: u64,
        quantize_mode: QuantizeMode,
        kind: PendingActionKind,
    ) -> Result<PendingActionId, LooperSyncError> {
        if self.pending.len() >= self.config.max_pending_actions {
            return Err(LooperSyncError::PendingQueueFull {
                limit: self.config.max_pending_actions,
            });
        }
        let effective_request = requested_frame.max(self.current_frame);
        let due_frame = self.timing.snap_frame(effective_request, quantize_mode);
        let action_id = self.alloc_action_id();
        let action = PendingQuantizedAction {
            action_id,
            requested_frame: effective_request,
            due_frame,
            quantize_mode,
            kind,
        };
        self.pending.insert((due_frame, action_id), action);
        Ok(action_id)
    }

    fn apply_action(&mut self, action: PendingQuantizedAction) -> Vec<AppliedLooperEvent> {
        match action.kind {
            PendingActionKind::CommitOverdub {
                track_id,
                blend_policy,
                input_peak_permille,
                label,
            } => self.apply_commit_overdub(
                action.action_id,
                action.due_frame,
                track_id,
                blend_policy,
                input_peak_permille,
                label,
            ),
            PendingActionKind::ApplyMultiply {
                track_id,
                target_factor,
                label,
            } => self.apply_multiply(
                action.action_id,
                action.due_frame,
                track_id,
                target_factor,
                label,
            ),
            PendingActionKind::Undo { track_id, scope } => {
                self.apply_undo(action.action_id, action.due_frame, track_id, scope)
            }
            PendingActionKind::Redo { track_id, scope } => {
                self.apply_redo(action.action_id, action.due_frame, track_id, scope)
            }
        }
    }

    fn apply_commit_overdub(
        &mut self,
        action_id: PendingActionId,
        applied_frame: u64,
        track_id: LooperTrackId,
        blend_policy: OverdubBlendPolicy,
        input_peak_permille: u16,
        label: String,
    ) -> Vec<AppliedLooperEvent> {
        let max_layers = self.config.max_layers_per_track;
        let max_undo = self.config.max_undo_depth;
        let layer_id = self.alloc_layer_id();

        let Some(track) = self.tracks.get_mut(&track_id) else {
            return vec![AppliedLooperEvent::ActionSkipped {
                action_id,
                applied_frame,
                reason: format!("轨道 {} 已不存在，跳过叠录提交", track_id.0),
            }];
        };

        if track.active_layer_count() >= max_layers {
            return vec![AppliedLooperEvent::ActionSkipped {
                action_id,
                applied_frame,
                reason: format!("轨道 {} 已达最大叠录层数 {}", track_id.0, max_layers),
            }];
        }

        let previous_peak = track.estimated_peak_permille;
        let projected_peak =
            blend_policy.project_peak_after_pass(previous_peak, input_peak_permille);
        let headroom_warning = projected_peak > blend_policy.max_peak_permille;
        let span = track.effective_bars();

        track.active_blend_policy = blend_policy;
        track.estimated_peak_permille = projected_peak;
        track.layers.push(LoopLayerRecord {
            layer_id,
            track_id,
            kind: LoopLayerKind::Overdub,
            status: LayerStatus::Active,
            committed_frame: applied_frame,
            bar_span: span,
            blend_policy,
            peak_permille: input_peak_permille,
            label,
        });
        track.redo_stack.clear();
        Self::push_undo_bounded(
            &mut track.undo_stack,
            UndoEntry::CommitOverdub {
                layer_id,
                previous_peak_permille: previous_peak,
                new_peak_permille: projected_peak,
            },
            max_undo,
        );

        vec![AppliedLooperEvent::OverdubCommitted {
            track_id,
            layer_id,
            applied_frame,
            estimated_peak_permille: projected_peak,
            headroom_warning,
        }]
    }

    fn apply_multiply(
        &mut self,
        action_id: PendingActionId,
        applied_frame: u64,
        track_id: LooperTrackId,
        target_factor: u32,
        label: String,
    ) -> Vec<AppliedLooperEvent> {
        let max_undo = self.config.max_undo_depth;
        let layer_id = self.alloc_layer_id();

        let Some(track) = self.tracks.get_mut(&track_id) else {
            return vec![AppliedLooperEvent::ActionSkipped {
                action_id,
                applied_frame,
                reason: format!("轨道 {} 已不存在，跳过倍增操作", track_id.0),
            }];
        };

        let previous_factor = track.cycle_factor;
        let new_length_frames = track
            .base_length_frames
            .saturating_mul(u64::from(target_factor));
        let blend_policy = track.active_blend_policy;
        let span = track.base_bars.saturating_mul(target_factor);

        track.cycle_factor = target_factor;
        track.current_length_frames = new_length_frames;
        track.layers.push(LoopLayerRecord {
            layer_id,
            track_id,
            kind: LoopLayerKind::MultiplyExtension,
            status: LayerStatus::Active,
            committed_frame: applied_frame,
            bar_span: span,
            blend_policy,
            peak_permille: track.estimated_peak_permille,
            label,
        });
        track.redo_stack.clear();
        Self::push_undo_bounded(
            &mut track.undo_stack,
            UndoEntry::ApplyMultiply {
                previous_factor,
                new_factor: target_factor,
                extension_layer_id: layer_id,
            },
            max_undo,
        );

        vec![AppliedLooperEvent::MultiplyApplied {
            track_id,
            layer_id,
            applied_frame,
            previous_factor,
            new_factor: target_factor,
            new_length_frames,
        }]
    }

    fn apply_undo(
        &mut self,
        action_id: PendingActionId,
        applied_frame: u64,
        primary_track_id: LooperTrackId,
        scope: UndoScope,
    ) -> Vec<AppliedLooperEvent> {
        let targets = self.resolve_scope_targets(primary_track_id, scope);
        let mut events = Vec::new();
        for tid in targets {
            let Some(track) = self.tracks.get_mut(&tid) else {
                continue;
            };
            let Some(entry) = track.undo_stack.pop() else {
                if tid == primary_track_id {
                    events.push(AppliedLooperEvent::ActionSkipped {
                        action_id,
                        applied_frame,
                        reason: format!("轨道 {} 撤销栈为空", tid.0),
                    });
                }
                continue;
            };

            let description = match &entry {
                UndoEntry::CommitOverdub {
                    layer_id,
                    previous_peak_permille,
                    ..
                } => {
                    if let Some(layer) = track.layers.iter_mut().find(|l| l.layer_id == *layer_id) {
                        layer.status = LayerStatus::Undone;
                    }
                    track.estimated_peak_permille = *previous_peak_permille;
                    format!("已撤销叠录层 {}", layer_id.0)
                }
                UndoEntry::ApplyMultiply {
                    previous_factor,
                    extension_layer_id,
                    ..
                } => {
                    if let Some(layer) = track
                        .layers
                        .iter_mut()
                        .find(|l| l.layer_id == *extension_layer_id)
                    {
                        layer.status = LayerStatus::Undone;
                    }
                    track.cycle_factor = *previous_factor;
                    track.current_length_frames = track
                        .base_length_frames
                        .saturating_mul(u64::from(*previous_factor));
                    format!("已撤销倍增并恢复系数 {}x", previous_factor)
                }
            };

            track.redo_stack.push(entry);
            events.push(AppliedLooperEvent::UndoExecuted {
                track_id: tid,
                applied_frame,
                reverted_description: description,
            });
        }
        events
    }

    fn apply_redo(
        &mut self,
        action_id: PendingActionId,
        applied_frame: u64,
        primary_track_id: LooperTrackId,
        scope: UndoScope,
    ) -> Vec<AppliedLooperEvent> {
        let targets = self.resolve_scope_targets(primary_track_id, scope);
        let mut events = Vec::new();
        for tid in targets {
            let Some(track) = self.tracks.get_mut(&tid) else {
                continue;
            };
            let Some(entry) = track.redo_stack.pop() else {
                if tid == primary_track_id {
                    events.push(AppliedLooperEvent::ActionSkipped {
                        action_id,
                        applied_frame,
                        reason: format!("轨道 {} 重做栈为空", tid.0),
                    });
                }
                continue;
            };

            let description = match &entry {
                UndoEntry::CommitOverdub {
                    layer_id,
                    new_peak_permille,
                    ..
                } => {
                    if let Some(layer) = track.layers.iter_mut().find(|l| l.layer_id == *layer_id) {
                        layer.status = LayerStatus::Active;
                    }
                    track.estimated_peak_permille = *new_peak_permille;
                    format!("已重做叠录层 {}", layer_id.0)
                }
                UndoEntry::ApplyMultiply {
                    new_factor,
                    extension_layer_id,
                    ..
                } => {
                    if let Some(layer) = track
                        .layers
                        .iter_mut()
                        .find(|l| l.layer_id == *extension_layer_id)
                    {
                        layer.status = LayerStatus::Active;
                    }
                    track.cycle_factor = *new_factor;
                    track.current_length_frames = track
                        .base_length_frames
                        .saturating_mul(u64::from(*new_factor));
                    format!("已重做倍增至系数 {}x", new_factor)
                }
            };

            track.undo_stack.push(entry);
            events.push(AppliedLooperEvent::RedoExecuted {
                track_id: tid,
                applied_frame,
                restored_description: description,
            });
        }
        events
    }

    fn resolve_scope_targets(
        &self,
        primary_track_id: LooperTrackId,
        scope: UndoScope,
    ) -> Vec<LooperTrackId> {
        match scope {
            UndoScope::TrackOnly => vec![primary_track_id],
            UndoScope::AllSyncedTracks => self
                .tracks
                .iter()
                .filter(|(tid, track)| **tid == primary_track_id || track.sync_locked)
                .map(|(tid, _)| *tid)
                .collect(),
        }
    }

    fn push_undo_bounded(stack: &mut Vec<UndoEntry>, entry: UndoEntry, max_depth: usize) {
        if max_depth == 0 {
            return;
        }
        if stack.len() >= max_depth {
            stack.remove(0);
        }
        stack.push(entry);
    }

    fn alloc_layer_id(&mut self) -> LoopLayerId {
        let id = LoopLayerId(self.next_layer_id);
        self.next_layer_id = self.next_layer_id.saturating_add(1);
        id
    }

    fn alloc_action_id(&mut self) -> PendingActionId {
        let id = PendingActionId(self.next_action_id);
        self.next_action_id = self.next_action_id.saturating_add(1);
        id
    }
}

#[cfg(test)]
mod tests;
