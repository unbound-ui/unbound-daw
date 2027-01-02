use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DummyClipTriggerError {
    InvalidConfig(String),
    EmptyIdentifier(&'static str),
    DuplicateFxChain(String),
    FxChainNotFound(String),
    DuplicateParameter(String),
    ParameterNotFound(String),
    DuplicateClip(String),
    ClipNotFound(String),
    DuplicateScene(String),
    SceneNotFound(String),
    InvalidEnvelope(String),
    InvalidValueRange(String),
    ConflictDetected(String),
    NonMonotonicTick { previous: u64, current: u64 },
    SceneEmpty(String),
    TriggerLocked(String),
}

impl fmt::Display for DummyClipTriggerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "配置无效：{}", msg),
            Self::EmptyIdentifier(field) => write!(f, "标识字段不能为空：{}", field),
            Self::DuplicateFxChain(id) => write!(f, "效果链已存在：{}", id),
            Self::FxChainNotFound(id) => write!(f, "未找到效果链：{}", id),
            Self::DuplicateParameter(id) => write!(f, "效果链参数已存在：{}", id),
            Self::ParameterNotFound(id) => write!(f, "未找到效果链参数：{}", id),
            Self::DuplicateClip(id) => write!(f, "哑片段已存在：{}", id),
            Self::ClipNotFound(id) => write!(f, "未找到哑片段：{}", id),
            Self::DuplicateScene(id) => write!(f, "场景已存在：{}", id),
            Self::SceneNotFound(id) => write!(f, "未找到场景：{}", id),
            Self::InvalidEnvelope(msg) => write!(f, "包络定义无效：{}", msg),
            Self::InvalidValueRange(msg) => write!(f, "参数取值范围无效：{}", msg),
            Self::ConflictDetected(msg) => write!(f, "效果链参数触发冲突：{}", msg),
            Self::NonMonotonicTick { previous, current } => {
                write!(
                    f,
                    "时钟刻必须单调递增，上一刻为 {}，当前刻为 {}",
                    previous, current
                )
            }
            Self::SceneEmpty(id) => write!(f, "场景未绑定任何哑片段：{}", id),
            Self::TriggerLocked(id) => write!(f, "当前触发器已锁定，拒绝执行：{}", id),
        }
    }
}

impl std::error::Error for DummyClipTriggerError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeCurveKind {
    Linear,
    StepHold,
    EaseIn,
    EaseOut,
    SmoothStep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeLoopMode {
    OneShot,
    Loop,
    PingPong,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchQuantization {
    Immediate,
    Beat,
    HalfBar,
    Bar,
    TwoBars,
    FourBars,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetriggerPolicy {
    RestartFromZero,
    ContinuePhase,
    IgnoreIfActive,
    CrossfadeTakeover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictResolution {
    LatestWins,
    HigherPriority,
    AverageBlend,
    Reject,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FollowActionKind {
    None,
    StopClip,
    TriggerNextInScene,
    TriggerClip(String),
    RestoreBaseline,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipTriggerState {
    Idle,
    Armed,
    Playing,
    Stopping,
    Completed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditEventKind {
    ClipArmed,
    ClipTriggered,
    ClipStopped,
    ClipCompleted,
    BaselineRestored,
    ConflictResolved,
    FollowActionFired,
    SceneTriggered,
    PanicCleared,
    LockChanged,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FxParameterSpec {
    pub param_id: String,
    pub label: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub bypass_threshold: Option<f64>,
    pub smooth_time_ms: f64,
}

impl FxParameterSpec {
    pub fn validate(&self) -> Result<(), DummyClipTriggerError> {
        if self.param_id.trim().is_empty() {
            return Err(DummyClipTriggerError::EmptyIdentifier("参数编号"));
        }
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.default_value.is_finite()
        {
            return Err(DummyClipTriggerError::InvalidValueRange(
                "参数最小、最大与默认值必须为有限数值".to_string(),
            ));
        }
        if self.max_value <= self.min_value {
            return Err(DummyClipTriggerError::InvalidValueRange(
                "参数最大值必须大于最小值".to_string(),
            ));
        }
        if self.default_value < self.min_value || self.default_value > self.max_value {
            return Err(DummyClipTriggerError::InvalidValueRange(
                "参数默认值必须落在最小与最大值区间内".to_string(),
            ));
        }
        if let Some(threshold) = self.bypass_threshold {
            if !threshold.is_finite() || !(0.0..=1.0).contains(&threshold) {
                return Err(DummyClipTriggerError::InvalidValueRange(
                    "旁通阈值归一化数值必须位于 0.0 到 1.0 之间".to_string(),
                ));
            }
        }
        if !self.smooth_time_ms.is_finite() || self.smooth_time_ms < 0.0 {
            return Err(DummyClipTriggerError::InvalidValueRange(
                "参数平滑时长必须为非负有限数值".to_string(),
            ));
        }
        Ok(())
    }

    pub fn normalize(&self, raw: f64) -> f64 {
        ((raw - self.min_value) / (self.max_value - self.min_value)).clamp(0.0, 1.0)
    }

    pub fn scale(&self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        self.min_value + (self.max_value - self.min_value) * clamped
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FxChainSpec {
    pub chain_id: String,
    pub track_id: String,
    pub label: String,
    pub bypassed: bool,
    pub parameters: BTreeMap<String, FxParameterSpec>,
}

impl FxChainSpec {
    pub fn validate(&self) -> Result<(), DummyClipTriggerError> {
        if self.chain_id.trim().is_empty() {
            return Err(DummyClipTriggerError::EmptyIdentifier("效果链编号"));
        }
        if self.track_id.trim().is_empty() {
            return Err(DummyClipTriggerError::EmptyIdentifier("音轨编号"));
        }
        if self.parameters.is_empty() {
            return Err(DummyClipTriggerError::InvalidConfig(
                "效果链至少需要注册一个可调制参数".to_string(),
            ));
        }
        for (key, spec) in &self.parameters {
            if key != &spec.param_id {
                return Err(DummyClipTriggerError::InvalidConfig(format!(
                    "参数映射键 {} 与参数编号 {} 不一致",
                    key, spec.param_id
                )));
            }
            spec.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopePoint {
    pub beat_offset: f64,
    pub normalized_value: f64,
    pub curve: EnvelopeCurveKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnvelopeLane {
    pub chain_id: String,
    pub param_id: String,
    pub loop_mode: EnvelopeLoopMode,
    pub length_beats: f64,
    pub points: Vec<EnvelopePoint>,
    pub blend_weight: f64,
    pub restore_on_stop: bool,
}

impl EnvelopeLane {
    pub fn validate(&self) -> Result<(), DummyClipTriggerError> {
        if self.chain_id.trim().is_empty() {
            return Err(DummyClipTriggerError::EmptyIdentifier("包络目标效果链编号"));
        }
        if self.param_id.trim().is_empty() {
            return Err(DummyClipTriggerError::EmptyIdentifier("包络目标参数编号"));
        }
        if !self.length_beats.is_finite() || self.length_beats <= 0.0 {
            return Err(DummyClipTriggerError::InvalidEnvelope(
                "包络长度拍数必须为正有限数值".to_string(),
            ));
        }
        if !self.blend_weight.is_finite() || !(0.0..=1.0).contains(&self.blend_weight) {
            return Err(DummyClipTriggerError::InvalidEnvelope(
                "包络混合权重必须位于 0.0 到 1.0 之间".to_string(),
            ));
        }
        if self.points.is_empty() {
            return Err(DummyClipTriggerError::InvalidEnvelope(
                "包络轨道至少需要一个控制点".to_string(),
            ));
        }
        let mut prev_offset: Option<f64> = None;
        for pt in &self.points {
            if !pt.beat_offset.is_finite()
                || pt.beat_offset < 0.0
                || pt.beat_offset > self.length_beats
            {
                return Err(DummyClipTriggerError::InvalidEnvelope(
                    "包络控制点拍偏移必须位于 0.0 到包络长度之间".to_string(),
                ));
            }
            if !pt.normalized_value.is_finite() || !(0.0..=1.0).contains(&pt.normalized_value) {
                return Err(DummyClipTriggerError::InvalidEnvelope(
                    "包络控制点归一化值必须位于 0.0 到 1.0 之间".to_string(),
                ));
            }
            if let Some(prev) = prev_offset {
                if pt.beat_offset < prev {
                    return Err(DummyClipTriggerError::InvalidEnvelope(
                        "包络控制点拍偏移必须按非递减顺序排列".to_string(),
                    ));
                }
            }
            prev_offset = Some(pt.beat_offset);
        }
        Ok(())
    }

    pub fn sample_at_beat(&self, elapsed_beats: f64) -> f64 {
        let pos = map_loop_position(elapsed_beats.max(0.0), self.length_beats, self.loop_mode);
        let first = self.points[0];
        if pos <= first.beat_offset {
            return first.normalized_value;
        }
        for pair in self.points.windows(2) {
            let a = pair[0];
            let b = pair[1];
            if pos < b.beat_offset {
                let span = b.beat_offset - a.beat_offset;
                if span <= 1e-12 || matches!(a.curve, EnvelopeCurveKind::StepHold) {
                    return a.normalized_value;
                }
                let raw_t = ((pos - a.beat_offset) / span).clamp(0.0, 1.0);
                let shaped = shape_curve(raw_t, a.curve);
                return (a.normalized_value + (b.normalized_value - a.normalized_value) * shaped)
                    .clamp(0.0, 1.0);
            }
            if (pos - b.beat_offset).abs() <= 1e-12 {
                return b.normalized_value;
            }
        }
        self.points[self.points.len() - 1].normalized_value
    }
}

fn map_loop_position(elapsed: f64, length: f64, mode: EnvelopeLoopMode) -> f64 {
    if length <= 0.0 {
        return 0.0;
    }
    match mode {
        EnvelopeLoopMode::OneShot => elapsed.min(length),
        EnvelopeLoopMode::Loop => elapsed.rem_euclid(length),
        EnvelopeLoopMode::PingPong => {
            let cycle = length * 2.0;
            let phase = elapsed.rem_euclid(cycle);
            if phase <= length {
                phase
            } else {
                cycle - phase
            }
        }
    }
}

fn shape_curve(t: f64, kind: EnvelopeCurveKind) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    match kind {
        EnvelopeCurveKind::Linear => clamped,
        EnvelopeCurveKind::StepHold => 0.0,
        EnvelopeCurveKind::EaseIn => clamped * clamped,
        EnvelopeCurveKind::EaseOut => 1.0 - (1.0 - clamped) * (1.0 - clamped),
        EnvelopeCurveKind::SmoothStep => clamped * clamped * (3.0 - 2.0 * clamped),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DummyClipSpec {
    pub clip_id: String,
    pub label: String,
    pub track_id: String,
    pub length_beats: f64,
    pub quantization: LaunchQuantization,
    pub retrigger_policy: RetriggerPolicy,
    pub priority: u8,
    pub exclusive_group: Option<String>,
    pub fade_in_beats: f64,
    pub fade_out_beats: f64,
    pub follow_action: FollowActionKind,
    pub lanes: Vec<EnvelopeLane>,
}

impl DummyClipSpec {
    pub fn validate(&self) -> Result<(), DummyClipTriggerError> {
        if self.clip_id.trim().is_empty() {
            return Err(DummyClipTriggerError::EmptyIdentifier("哑片段编号"));
        }
        if self.track_id.trim().is_empty() {
            return Err(DummyClipTriggerError::EmptyIdentifier("音轨编号"));
        }
        if !self.length_beats.is_finite() || self.length_beats <= 0.0 {
            return Err(DummyClipTriggerError::InvalidEnvelope(
                "哑片段长度拍数必须为正有限数值".to_string(),
            ));
        }
        if !self.fade_in_beats.is_finite() || self.fade_in_beats < 0.0 {
            return Err(DummyClipTriggerError::InvalidEnvelope(
                "淡入拍数必须为非负有限数值".to_string(),
            ));
        }
        if !self.fade_out_beats.is_finite() || self.fade_out_beats < 0.0 {
            return Err(DummyClipTriggerError::InvalidEnvelope(
                "淡出拍数必须为非负有限数值".to_string(),
            ));
        }
        if self.fade_in_beats + self.fade_out_beats > self.length_beats {
            return Err(DummyClipTriggerError::InvalidEnvelope(
                "淡入与淡出拍数之和不得超过哑片段总长度".to_string(),
            ));
        }
        if self.lanes.is_empty() {
            return Err(DummyClipTriggerError::InvalidEnvelope(
                "哑片段至少需要包含一条包络轨道".to_string(),
            ));
        }
        let mut seen = BTreeSet::new();
        for lane in &self.lanes {
            lane.validate()?;
            let key = (lane.chain_id.clone(), lane.param_id.clone());
            if !seen.insert(key) {
                return Err(DummyClipTriggerError::DuplicateParameter(format!(
                    "{}:{}",
                    lane.chain_id, lane.param_id
                )));
            }
        }
        Ok(())
    }

    pub fn is_one_shot(&self) -> bool {
        self.lanes
            .iter()
            .all(|lane| matches!(lane.loop_mode, EnvelopeLoopMode::OneShot))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneTriggerSpec {
    pub scene_id: String,
    pub label: String,
    pub clip_ids: Vec<String>,
    pub quantization: LaunchQuantization,
    pub conflict_resolution: ConflictResolution,
    pub auto_stop_other_scenes: bool,
    pub restore_unmapped_baselines: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineConfig {
    pub beats_per_bar: u8,
    pub ticks_per_beat: u64,
    pub default_conflict_resolution: ConflictResolution,
    pub max_active_clips: usize,
    pub max_audit_events: usize,
    pub allow_exclusive_group_preempt: bool,
    pub fade_floor_epsilon: f64,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            beats_per_bar: 4,
            ticks_per_beat: 960,
            default_conflict_resolution: ConflictResolution::HigherPriority,
            max_active_clips: 64,
            max_audit_events: 256,
            allow_exclusive_group_preempt: true,
            fade_floor_epsilon: 1e-6,
        }
    }
}

impl EngineConfig {
    pub fn validate(&self) -> Result<(), DummyClipTriggerError> {
        if self.beats_per_bar == 0 || self.beats_per_bar > 16 {
            return Err(DummyClipTriggerError::InvalidConfig(
                "每小节拍数必须位于 1 到 16 之间".to_string(),
            ));
        }
        if self.ticks_per_beat == 0 {
            return Err(DummyClipTriggerError::InvalidConfig(
                "每拍时钟刻数必须大于 0".to_string(),
            ));
        }
        if self.max_active_clips == 0 {
            return Err(DummyClipTriggerError::InvalidConfig(
                "最大并发激活哑片段数必须大于 0".to_string(),
            ));
        }
        if self.max_audit_events == 0 {
            return Err(DummyClipTriggerError::InvalidConfig(
                "最大审计事件数必须大于 0".to_string(),
            ));
        }
        if !self.fade_floor_epsilon.is_finite()
            || self.fade_floor_epsilon <= 0.0
            || self.fade_floor_epsilon >= 0.5
        {
            return Err(DummyClipTriggerError::InvalidConfig(
                "淡入淡出底噪阈值必须位于 0.0 到 0.5 开区间内".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveClipRuntime {
    pub clip_id: String,
    pub state: ClipTriggerState,
    pub armed_at_tick: Option<u64>,
    pub start_tick: u64,
    pub stop_requested_at_tick: Option<u64>,
    pub priority: u8,
    pub retrigger_count: u64,
    pub source_scene_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EvaluatedParamTarget {
    pub chain_id: String,
    pub param_id: String,
    pub normalized_value: f64,
    pub scaled_value: f64,
    pub is_bypassed_by_threshold: bool,
    pub contributing_clips: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEvent {
    pub seq: u64,
    pub tick: u64,
    pub kind: AuditEventKind,
    pub subject_id: String,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EngineSummary {
    pub current_tick: u64,
    pub chain_count: usize,
    pub clip_count: usize,
    pub scene_count: usize,
    pub armed_count: usize,
    pub playing_count: usize,
    pub stopping_count: usize,
    pub locked: bool,
    pub audit_event_count: usize,
    pub fingerprint: u64,
}

#[derive(Clone, Debug)]
struct ParamContribution {
    clip_id: String,
    priority: u8,
    start_tick: u64,
    value: f64,
    weight: f64,
}

#[derive(Clone, Debug)]
pub struct DummyClipFxTriggerEngine {
    config: EngineConfig,
    chains: BTreeMap<String, FxChainSpec>,
    clips: BTreeMap<String, DummyClipSpec>,
    scenes: BTreeMap<String, SceneTriggerSpec>,
    active_clips: BTreeMap<String, ActiveClipRuntime>,
    baseline_values: BTreeMap<(String, String), f64>,
    current_tick: u64,
    active_conflict_policy: ConflictResolution,
    locked: bool,
    audit_seq: u64,
    audit_log: Vec<AuditEvent>,
}

impl DummyClipFxTriggerEngine {
    pub fn new(config: EngineConfig) -> Result<Self, DummyClipTriggerError> {
        config.validate()?;
        let default_policy = config.default_conflict_resolution;
        Ok(Self {
            config,
            chains: BTreeMap::new(),
            clips: BTreeMap::new(),
            scenes: BTreeMap::new(),
            active_clips: BTreeMap::new(),
            baseline_values: BTreeMap::new(),
            current_tick: 0,
            active_conflict_policy: default_policy,
            locked: false,
            audit_seq: 0,
            audit_log: Vec::new(),
        })
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn is_locked(&self) -> bool {
        self.locked
    }

    pub fn active_clips(&self) -> &BTreeMap<String, ActiveClipRuntime> {
        &self.active_clips
    }

    pub fn audit_events(&self) -> &[AuditEvent] {
        &self.audit_log
    }

    pub fn register_fx_chain(&mut self, chain: FxChainSpec) -> Result<(), DummyClipTriggerError> {
        chain.validate()?;
        if self.chains.contains_key(&chain.chain_id) {
            return Err(DummyClipTriggerError::DuplicateFxChain(chain.chain_id));
        }
        for (param_id, spec) in &chain.parameters {
            self.baseline_values.insert(
                (chain.chain_id.clone(), param_id.clone()),
                spec.normalize(spec.default_value),
            );
        }
        self.chains.insert(chain.chain_id.clone(), chain);
        Ok(())
    }

    pub fn register_dummy_clip(
        &mut self,
        clip: DummyClipSpec,
    ) -> Result<(), DummyClipTriggerError> {
        clip.validate()?;
        if self.clips.contains_key(&clip.clip_id) {
            return Err(DummyClipTriggerError::DuplicateClip(clip.clip_id));
        }
        for lane in &clip.lanes {
            let chain = self
                .chains
                .get(&lane.chain_id)
                .ok_or_else(|| DummyClipTriggerError::FxChainNotFound(lane.chain_id.clone()))?;
            if !chain.parameters.contains_key(&lane.param_id) {
                return Err(DummyClipTriggerError::ParameterNotFound(format!(
                    "{}:{}",
                    lane.chain_id, lane.param_id
                )));
            }
        }
        self.clips.insert(clip.clip_id.clone(), clip);
        Ok(())
    }

    pub fn register_scene(&mut self, scene: SceneTriggerSpec) -> Result<(), DummyClipTriggerError> {
        if scene.scene_id.trim().is_empty() {
            return Err(DummyClipTriggerError::EmptyIdentifier("场景编号"));
        }
        if scene.clip_ids.is_empty() {
            return Err(DummyClipTriggerError::SceneEmpty(scene.scene_id));
        }
        if self.scenes.contains_key(&scene.scene_id) {
            return Err(DummyClipTriggerError::DuplicateScene(scene.scene_id));
        }
        let mut seen = BTreeSet::new();
        for clip_id in &scene.clip_ids {
            if !self.clips.contains_key(clip_id) {
                return Err(DummyClipTriggerError::ClipNotFound(clip_id.clone()));
            }
            if !seen.insert(clip_id.clone()) {
                return Err(DummyClipTriggerError::InvalidConfig(format!(
                    "场景 {} 重复引用哑片段 {}",
                    scene.scene_id, clip_id
                )));
            }
        }
        self.scenes.insert(scene.scene_id.clone(), scene);
        Ok(())
    }

    pub fn set_locked(&mut self, locked: bool, tick: u64) {
        self.locked = locked;
        let detail = if locked {
            "触发器已进入演出防误触锁定状态".to_string()
        } else {
            "触发器已解除锁定状态".to_string()
        };
        self.push_audit(tick, AuditEventKind::LockChanged, "engine", detail);
    }

    pub fn next_quantized_tick(&self, current_tick: u64, q: LaunchQuantization) -> u64 {
        let tpb = self.config.ticks_per_beat;
        let bar = tpb.saturating_mul(u64::from(self.config.beats_per_bar));
        let grid = match q {
            LaunchQuantization::Immediate => return current_tick,
            LaunchQuantization::Beat => tpb,
            LaunchQuantization::HalfBar => (bar / 2).max(1),
            LaunchQuantization::Bar => bar,
            LaunchQuantization::TwoBars => bar.saturating_mul(2),
            LaunchQuantization::FourBars => bar.saturating_mul(4),
        };
        if grid == 0 {
            return current_tick;
        }
        let rem = current_tick % grid;
        if rem == 0 {
            current_tick
        } else {
            current_tick.saturating_add(grid - rem)
        }
    }

    pub fn trigger_clip(
        &mut self,
        clip_id: &str,
        tick: u64,
        scene_id: Option<&str>,
    ) -> Result<u64, DummyClipTriggerError> {
        if self.locked {
            return Err(DummyClipTriggerError::TriggerLocked(clip_id.to_string()));
        }
        if tick < self.current_tick {
            return Err(DummyClipTriggerError::NonMonotonicTick {
                previous: self.current_tick,
                current: tick,
            });
        }
        let clip = self
            .clips
            .get(clip_id)
            .cloned()
            .ok_or_else(|| DummyClipTriggerError::ClipNotFound(clip_id.to_string()))?;
        let launch_tick = self.next_quantized_tick(tick, clip.quantization);
        self.activate_clip_with_launch(&clip, tick, launch_tick, scene_id)
    }

    pub fn trigger_scene(
        &mut self,
        scene_id: &str,
        tick: u64,
    ) -> Result<Vec<String>, DummyClipTriggerError> {
        if self.locked {
            return Err(DummyClipTriggerError::TriggerLocked(scene_id.to_string()));
        }
        if tick < self.current_tick {
            return Err(DummyClipTriggerError::NonMonotonicTick {
                previous: self.current_tick,
                current: tick,
            });
        }
        let scene = self
            .scenes
            .get(scene_id)
            .cloned()
            .ok_or_else(|| DummyClipTriggerError::SceneNotFound(scene_id.to_string()))?;
        let launch_tick = self.next_quantized_tick(tick, scene.quantization);
        if scene.conflict_resolution == ConflictResolution::Reject {
            let mut param_owners: BTreeMap<(String, String), String> = BTreeMap::new();
            for clip_id in &scene.clip_ids {
                if let Some(clip) = self.clips.get(clip_id) {
                    for lane in &clip.lanes {
                        let key = (lane.chain_id.clone(), lane.param_id.clone());
                        if let Some(owner) = param_owners.insert(key.clone(), clip_id.clone()) {
                            return Err(DummyClipTriggerError::ConflictDetected(format!(
                                "参数 {}:{} 同时被哑片段 {} 与 {} 调制",
                                key.0, key.1, owner, clip_id
                            )));
                        }
                    }
                }
            }
        }
        if scene.auto_stop_other_scenes {
            let target_set: BTreeSet<String> = scene.clip_ids.iter().cloned().collect();
            let to_stop: Vec<String> = self
                .active_clips
                .iter()
                .filter(|(id, rt)| {
                    !target_set.contains(*id)
                        && matches!(
                            rt.state,
                            ClipTriggerState::Armed | ClipTriggerState::Playing
                        )
                })
                .map(|(id, _)| id.clone())
                .collect();
            for id in to_stop {
                self.stop_clip_internal(&id, tick);
            }
        }
        if scene.restore_unmapped_baselines {
            let mut mapped = BTreeSet::new();
            for clip_id in &scene.clip_ids {
                if let Some(clip) = self.clips.get(clip_id) {
                    for lane in &clip.lanes {
                        mapped.insert((lane.chain_id.clone(), lane.param_id.clone()));
                    }
                }
            }
            let unmapped_keys: Vec<(String, String)> = self
                .baseline_values
                .keys()
                .filter(|key| !mapped.contains(*key))
                .cloned()
                .collect();
            for key in unmapped_keys {
                self.push_audit(
                    tick,
                    AuditEventKind::BaselineRestored,
                    &format!("{}:{}", key.0, key.1),
                    "场景切换时未映射参数已标记恢复基准值".to_string(),
                );
            }
        }
        self.active_conflict_policy = scene.conflict_resolution;
        let mut fired = Vec::with_capacity(scene.clip_ids.len());
        for clip_id in &scene.clip_ids {
            if let Some(clip) = self.clips.get(clip_id).cloned() {
                self.activate_clip_with_launch(&clip, tick, launch_tick, Some(&scene.scene_id))?;
                fired.push(clip_id.clone());
            }
        }
        self.push_audit(
            tick,
            AuditEventKind::SceneTriggered,
            &scene.scene_id,
            format!(
                "场景已触发 {} 个哑片段，生效刻 {}",
                fired.len(),
                launch_tick
            ),
        );
        Ok(fired)
    }

    pub fn stop_clip(&mut self, clip_id: &str, tick: u64) -> Result<(), DummyClipTriggerError> {
        if tick < self.current_tick {
            return Err(DummyClipTriggerError::NonMonotonicTick {
                previous: self.current_tick,
                current: tick,
            });
        }
        if !self.clips.contains_key(clip_id) {
            return Err(DummyClipTriggerError::ClipNotFound(clip_id.to_string()));
        }
        self.stop_clip_internal(clip_id, tick);
        Ok(())
    }

    pub fn panic_clear_all(&mut self, tick: u64) -> usize {
        let count = self.active_clips.len();
        self.active_clips.clear();
        self.push_audit(
            tick,
            AuditEventKind::PanicCleared,
            "engine",
            format!("紧急清场已停止全部 {} 个激活哑片段并恢复基准值", count),
        );
        count
    }

    pub fn advance_to(
        &mut self,
        tick: u64,
    ) -> Result<BTreeMap<(String, String), EvaluatedParamTarget>, DummyClipTriggerError> {
        if tick < self.current_tick {
            return Err(DummyClipTriggerError::NonMonotonicTick {
                previous: self.current_tick,
                current: tick,
            });
        }
        self.current_tick = tick;
        let tpb = self.config.ticks_per_beat as f64;
        let mut to_complete: Vec<(String, FollowActionKind, Option<String>)> = Vec::new();
        let mut to_remove: Vec<String> = Vec::new();
        let mut newly_triggered: Vec<String> = Vec::new();

        for (clip_id, rt) in &mut self.active_clips {
            if rt.state == ClipTriggerState::Armed && tick >= rt.start_tick {
                rt.state = ClipTriggerState::Playing;
                newly_triggered.push(clip_id.clone());
            }
            if let Some(clip) = self.clips.get(clip_id) {
                match rt.state {
                    ClipTriggerState::Playing => {
                        if clip.is_one_shot() {
                            let elapsed_beats = tick.saturating_sub(rt.start_tick) as f64 / tpb;
                            if elapsed_beats >= clip.length_beats {
                                rt.state = ClipTriggerState::Completed;
                                to_complete.push((
                                    clip_id.clone(),
                                    clip.follow_action.clone(),
                                    rt.source_scene_id.clone(),
                                ));
                            }
                        }
                    }
                    ClipTriggerState::Stopping => {
                        if let Some(stop_tick) = rt.stop_requested_at_tick {
                            let fade_out_ticks = (clip.fade_out_beats * tpb).round() as u64;
                            if tick >= stop_tick.saturating_add(fade_out_ticks) {
                                to_remove.push(clip_id.clone());
                            }
                        }
                    }
                    ClipTriggerState::Completed => {
                        to_remove.push(clip_id.clone());
                    }
                    ClipTriggerState::Idle | ClipTriggerState::Armed => {}
                }
            }
        }

        for id in newly_triggered {
            self.push_audit(
                tick,
                AuditEventKind::ClipTriggered,
                &id,
                "量化时钟到达，哑片段开始调制包络".to_string(),
            );
        }

        for id in &to_remove {
            self.active_clips.remove(id);
        }

        for (clip_id, action, scene_id) in to_complete {
            self.push_audit(
                tick,
                AuditEventKind::ClipCompleted,
                &clip_id,
                "单次哑片段包络播放完成".to_string(),
            );
            self.active_clips.remove(&clip_id);
            match action {
                FollowActionKind::None | FollowActionKind::StopClip => {}
                FollowActionKind::RestoreBaseline => {
                    self.push_audit(
                        tick,
                        AuditEventKind::BaselineRestored,
                        &clip_id,
                        "跟随动作触发基准参数恢复".to_string(),
                    );
                }
                FollowActionKind::TriggerClip(next_id) => {
                    if let Some(next_clip) = self.clips.get(&next_id).cloned() {
                        let _ = self.activate_clip_with_launch(
                            &next_clip,
                            tick,
                            tick,
                            scene_id.as_deref(),
                        );
                        self.push_audit(
                            tick,
                            AuditEventKind::FollowActionFired,
                            &clip_id,
                            format!("跟随动作已触发后续哑片段 {}", next_id),
                        );
                    }
                }
                FollowActionKind::TriggerNextInScene => {
                    if let Some(ref sid) = scene_id {
                        if let Some(scene) = self.scenes.get(sid) {
                            if let Some(idx) = scene.clip_ids.iter().position(|c| c == &clip_id) {
                                let next_idx = (idx + 1) % scene.clip_ids.len();
                                let next_id = scene.clip_ids[next_idx].clone();
                                if let Some(next_clip) = self.clips.get(&next_id).cloned() {
                                    let _ = self.activate_clip_with_launch(
                                        &next_clip,
                                        tick,
                                        tick,
                                        Some(sid.as_str()),
                                    );
                                    self.push_audit(
                                        tick,
                                        AuditEventKind::FollowActionFired,
                                        &clip_id,
                                        format!("跟随动作已切换至场景下一哑片段 {}", next_id),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        Ok(self.evaluate_at(tick))
    }

    pub fn evaluate_at(&self, tick: u64) -> BTreeMap<(String, String), EvaluatedParamTarget> {
        let tpb = self.config.ticks_per_beat as f64;
        let mut grouped: BTreeMap<(String, String), Vec<ParamContribution>> = BTreeMap::new();

        for (clip_id, rt) in &self.active_clips {
            if !matches!(
                rt.state,
                ClipTriggerState::Playing | ClipTriggerState::Stopping
            ) {
                continue;
            }
            if tick < rt.start_tick {
                continue;
            }
            let Some(clip) = self.clips.get(clip_id) else {
                continue;
            };
            let elapsed_beats = tick.saturating_sub(rt.start_tick) as f64 / tpb;
            let fade_in_gain = if clip.fade_in_beats > 0.0 && elapsed_beats < clip.fade_in_beats {
                (elapsed_beats / clip.fade_in_beats).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let fade_out_gain = if rt.state == ClipTriggerState::Stopping {
                if let Some(stop_tick) = rt.stop_requested_at_tick {
                    if clip.fade_out_beats > 0.0 {
                        let stop_elapsed = tick.saturating_sub(stop_tick) as f64 / tpb;
                        (1.0 - stop_elapsed / clip.fade_out_beats).clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                } else {
                    1.0
                }
            } else {
                1.0
            };
            let env_gain = fade_in_gain * fade_out_gain;
            if env_gain <= self.config.fade_floor_epsilon {
                continue;
            }
            for lane in &clip.lanes {
                let sampled = lane.sample_at_beat(elapsed_beats);
                let key = (lane.chain_id.clone(), lane.param_id.clone());
                grouped.entry(key).or_default().push(ParamContribution {
                    clip_id: clip_id.clone(),
                    priority: rt.priority,
                    start_tick: rt.start_tick,
                    value: sampled,
                    weight: (lane.blend_weight * env_gain).clamp(0.0, 1.0),
                });
            }
        }

        let mut result = BTreeMap::new();
        for (chain_id, chain) in &self.chains {
            for (param_id, spec) in &chain.parameters {
                let key = (chain_id.clone(), param_id.clone());
                let baseline = self
                    .baseline_values
                    .get(&key)
                    .copied()
                    .unwrap_or_else(|| spec.normalize(spec.default_value));
                let (normalized_value, contributing_clips) = if let Some(items) = grouped.get(&key)
                {
                    resolve_contributions(items, baseline, self.active_conflict_policy)
                } else {
                    (baseline, Vec::new())
                };
                let is_bypassed_by_threshold = chain.bypassed
                    || spec
                        .bypass_threshold
                        .is_some_and(|threshold| normalized_value <= threshold);
                result.insert(
                    key,
                    EvaluatedParamTarget {
                        chain_id: chain_id.clone(),
                        param_id: param_id.clone(),
                        normalized_value,
                        scaled_value: spec.scale(normalized_value),
                        is_bypassed_by_threshold,
                        contributing_clips,
                    },
                );
            }
        }
        result
    }

    pub fn summary(&self) -> EngineSummary {
        let mut armed_count = 0usize;
        let mut playing_count = 0usize;
        let mut stopping_count = 0usize;
        for rt in self.active_clips.values() {
            match rt.state {
                ClipTriggerState::Armed => armed_count += 1,
                ClipTriggerState::Playing => playing_count += 1,
                ClipTriggerState::Stopping => stopping_count += 1,
                ClipTriggerState::Idle | ClipTriggerState::Completed => {}
            }
        }
        let fingerprint = self.compute_fingerprint();
        EngineSummary {
            current_tick: self.current_tick,
            chain_count: self.chains.len(),
            clip_count: self.clips.len(),
            scene_count: self.scenes.len(),
            armed_count,
            playing_count,
            stopping_count,
            locked: self.locked,
            audit_event_count: self.audit_log.len(),
            fingerprint,
        }
    }

    fn activate_clip_with_launch(
        &mut self,
        clip: &DummyClipSpec,
        request_tick: u64,
        launch_tick: u64,
        scene_id: Option<&str>,
    ) -> Result<u64, DummyClipTriggerError> {
        if let Some(ref group) = clip.exclusive_group {
            if self.config.allow_exclusive_group_preempt {
                let preempt_ids: Vec<String> = self
                    .active_clips
                    .keys()
                    .filter(|id| {
                        *id != &clip.clip_id
                            && self.clips.get(*id).and_then(|c| c.exclusive_group.as_ref())
                                == Some(group)
                    })
                    .cloned()
                    .collect();
                for pid in preempt_ids {
                    self.stop_clip_internal(&pid, request_tick);
                }
            }
        }

        if let Some(existing) = self.active_clips.get_mut(&clip.clip_id) {
            match clip.retrigger_policy {
                RetriggerPolicy::IgnoreIfActive => {
                    return Ok(existing.start_tick);
                }
                RetriggerPolicy::ContinuePhase => {
                    existing.retrigger_count += 1;
                    existing.source_scene_id = scene_id.map(str::to_string);
                    return Ok(existing.start_tick);
                }
                RetriggerPolicy::RestartFromZero | RetriggerPolicy::CrossfadeTakeover => {
                    existing.retrigger_count += 1;
                    existing.start_tick = launch_tick;
                    existing.armed_at_tick = if launch_tick > request_tick {
                        Some(request_tick)
                    } else {
                        None
                    };
                    existing.stop_requested_at_tick = None;
                    existing.state = if launch_tick > request_tick {
                        ClipTriggerState::Armed
                    } else {
                        ClipTriggerState::Playing
                    };
                    existing.source_scene_id = scene_id.map(str::to_string);
                    let kind = if launch_tick > request_tick {
                        AuditEventKind::ClipArmed
                    } else {
                        AuditEventKind::ClipTriggered
                    };
                    self.push_audit(
                        request_tick,
                        kind,
                        &clip.clip_id,
                        format!("重触发策略生效，生效刻 {}", launch_tick),
                    );
                    return Ok(launch_tick);
                }
            }
        }

        if self.active_clips.len() >= self.config.max_active_clips {
            return Err(DummyClipTriggerError::InvalidConfig(
                "已达到最大并发激活哑片段数量上限".to_string(),
            ));
        }

        let state = if launch_tick > request_tick {
            ClipTriggerState::Armed
        } else {
            ClipTriggerState::Playing
        };
        let rt = ActiveClipRuntime {
            clip_id: clip.clip_id.clone(),
            state,
            armed_at_tick: if launch_tick > request_tick {
                Some(request_tick)
            } else {
                None
            },
            start_tick: launch_tick,
            stop_requested_at_tick: None,
            priority: clip.priority,
            retrigger_count: 0,
            source_scene_id: scene_id.map(str::to_string),
        };
        self.active_clips.insert(clip.clip_id.clone(), rt);
        let kind = if state == ClipTriggerState::Armed {
            AuditEventKind::ClipArmed
        } else {
            AuditEventKind::ClipTriggered
        };
        self.push_audit(
            request_tick,
            kind,
            &clip.clip_id,
            format!("哑片段已登记，生效刻 {}", launch_tick),
        );
        Ok(launch_tick)
    }

    fn stop_clip_internal(&mut self, clip_id: &str, tick: u64) {
        let should_restore = self
            .clips
            .get(clip_id)
            .is_some_and(|c| c.lanes.iter().any(|l| l.restore_on_stop));
        if let Some(rt) = self.active_clips.get_mut(clip_id) {
            let has_fade = self
                .clips
                .get(clip_id)
                .is_some_and(|c| c.fade_out_beats > 0.0);
            if has_fade && rt.state == ClipTriggerState::Playing {
                rt.state = ClipTriggerState::Stopping;
                rt.stop_requested_at_tick = Some(tick);
            } else {
                self.active_clips.remove(clip_id);
            }
            self.push_audit(
                tick,
                AuditEventKind::ClipStopped,
                clip_id,
                "哑片段已停止触发".to_string(),
            );
            if should_restore {
                self.push_audit(
                    tick,
                    AuditEventKind::BaselineRestored,
                    clip_id,
                    "停止后参数已回退至效果链基准值".to_string(),
                );
            }
        }
    }

    fn push_audit(&mut self, tick: u64, kind: AuditEventKind, subject_id: &str, detail: String) {
        self.audit_seq += 1;
        if self.audit_log.len() >= self.config.max_audit_events {
            self.audit_log.remove(0);
        }
        self.audit_log.push(AuditEvent {
            seq: self.audit_seq,
            tick,
            kind,
            subject_id: subject_id.to_string(),
            detail,
        });
    }

    fn compute_fingerprint(&self) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        let feed = |h: &mut u64, bytes: &[u8]| {
            for b in bytes {
                *h ^= u64::from(*b);
                *h = h.wrapping_mul(0x100000001b3);
            }
        };
        feed(&mut hash, &self.current_tick.to_le_bytes());
        feed(&mut hash, &[u8::from(self.locked)]);
        for id in self.chains.keys() {
            feed(&mut hash, id.as_bytes());
        }
        for id in self.clips.keys() {
            feed(&mut hash, id.as_bytes());
        }
        for (id, rt) in &self.active_clips {
            feed(&mut hash, id.as_bytes());
            feed(&mut hash, &[rt.state as u8, rt.priority]);
            feed(&mut hash, &rt.start_tick.to_le_bytes());
        }
        hash
    }
}

fn resolve_contributions(
    items: &[ParamContribution],
    baseline: f64,
    policy: ConflictResolution,
) -> (f64, Vec<String>) {
    let ids: Vec<String> = items.iter().map(|c| c.clip_id.clone()).collect();
    if items.is_empty() {
        return (baseline, ids);
    }
    if items.len() == 1 {
        let item = &items[0];
        let val = baseline + (item.value - baseline) * item.weight;
        return (val.clamp(0.0, 1.0), ids);
    }
    match policy {
        ConflictResolution::LatestWins | ConflictResolution::Reject => {
            let mut winner = &items[0];
            for item in &items[1..] {
                if (item.start_tick, item.clip_id.as_str())
                    >= (winner.start_tick, winner.clip_id.as_str())
                {
                    winner = item;
                }
            }
            let val = baseline + (winner.value - baseline) * winner.weight;
            (val.clamp(0.0, 1.0), ids)
        }
        ConflictResolution::HigherPriority => {
            let mut winner = &items[0];
            for item in &items[1..] {
                if (item.priority, item.start_tick, item.clip_id.as_str())
                    > (winner.priority, winner.start_tick, winner.clip_id.as_str())
                {
                    winner = item;
                }
            }
            let val = baseline + (winner.value - baseline) * winner.weight;
            (val.clamp(0.0, 1.0), ids)
        }
        ConflictResolution::AverageBlend => {
            let mut total_weight = 0.0;
            let mut weighted_sum = 0.0;
            for item in items {
                total_weight += item.weight;
                weighted_sum += item.value * item.weight;
            }
            if total_weight <= 1e-12 {
                (baseline, ids)
            } else {
                let blend = weighted_sum / total_weight;
                let mix = total_weight.min(1.0);
                let val = baseline + (blend - baseline) * mix;
                (val.clamp(0.0, 1.0), ids)
            }
        }
    }
}

#[cfg(test)]
mod tests;
