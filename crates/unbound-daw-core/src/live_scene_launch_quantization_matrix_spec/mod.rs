use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const TICKS_PER_QUARTER: u64 = 960;
const MIN_MULTI_BAR: u8 = 2;
const MAX_MULTI_BAR: u8 = 16;
const MIN_TIME_SIG_NUMERATOR: u8 = 1;
const MAX_TIME_SIG_NUMERATOR: u8 = 32;
const MAX_EVENT_LOG_CAPACITY: usize = 4096;

pub fn ticks_per_quarter() -> u64 {
    TICKS_PER_QUARTER
}

pub fn max_event_log_capacity() -> usize {
    MAX_EVENT_LOG_CAPACITY
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchMatrixError {
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    InvalidMultiBarCount { bars: u8 },
    GlobalQuantizationRecursive,
    InvalidClipLength { track_id: u16, scene_index: u16 },
    EmptyName { entity: &'static str },
    TrackNotFound { track_id: u16 },
    SceneNotFound { scene_index: u16 },
    MuteGroupNotFound { group_id: u16 },
    InvalidFollowAction { detail: String },
    TickOverflow { context: &'static str },
    TimeMovedBackward { current_tick: u64, target_tick: u64 },
    InvalidTempoBpm { tempo_bpm_x100: u32 },
}

impl fmt::Display for LaunchMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => write!(
                f,
                "拍号无效：{numerator}/{denominator}，分子须在 1 至 32 之间且分母须为 1、2、4、8、16 或 32"
            ),
            Self::InvalidMultiBarCount { bars } => write!(
                f,
                "多小节量化步长无效：{bars} 小节，须在 {MIN_MULTI_BAR} 至 {MAX_MULTI_BAR} 小节之间"
            ),
            Self::GlobalQuantizationRecursive => {
                write!(f, "全局量化不可设置为“跟随全局”，请指定具体量化网格")
            }
            Self::InvalidClipLength {
                track_id,
                scene_index,
            } => write!(
                f,
                "片段长度无效：轨道 {track_id} 场景 {scene_index} 的片段长度必须大于 0"
            ),
            Self::EmptyName { entity } => write!(f, "{entity}名称不能为空"),
            Self::TrackNotFound { track_id } => write!(f, "未找到指定轨道：轨道编号 {track_id}"),
            Self::SceneNotFound { scene_index } => {
                write!(f, "未找到指定场景：场景编号 {scene_index}")
            }
            Self::MuteGroupNotFound { group_id } => {
                write!(f, "未找到指定静音编组：编组编号 {group_id}")
            }
            Self::InvalidFollowAction { detail } => write!(f, "跟随动作配置无效：{detail}"),
            Self::TickOverflow { context } => write!(f, "时间刻计算溢出：{context}"),
            Self::TimeMovedBackward {
                current_tick,
                target_tick,
            } => write!(
                f,
                "传输时钟不可倒退：当前位置 {current_tick}，目标位置 {target_tick}"
            ),
            Self::InvalidTempoBpm { tempo_bpm_x100 } => write!(
                f,
                "场景速度无效：{tempo_bpm_x100}（百分之一拍/分），须在 2000 至 99900 之间"
            ),
        }
    }
}

impl std::error::Error for LaunchMatrixError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, LaunchMatrixError> {
        let valid_den = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator < MIN_TIME_SIG_NUMERATOR || numerator > MAX_TIME_SIG_NUMERATOR || !valid_den {
            return Err(LaunchMatrixError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn common_four_four() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }

    pub fn validate(self) -> Result<(), LaunchMatrixError> {
        let _ = Self::new(self.numerator, self.denominator)?;
        Ok(())
    }

    pub fn beat_ticks(self) -> Result<u64, LaunchMatrixError> {
        self.validate()?;
        let whole_note_ticks =
            TICKS_PER_QUARTER
                .checked_mul(4)
                .ok_or(LaunchMatrixError::TickOverflow {
                    context: "全音符时间刻计算",
                })?;
        Ok(whole_note_ticks / u64::from(self.denominator))
    }

    pub fn bar_ticks(self) -> Result<u64, LaunchMatrixError> {
        let beat = self.beat_ticks()?;
        beat.checked_mul(u64::from(self.numerator))
            .ok_or(LaunchMatrixError::TickOverflow {
                context: "小节时间刻计算",
            })
    }

    pub fn position_at(self, tick: u64) -> Result<TransportPosition, LaunchMatrixError> {
        let bar_len = self.bar_ticks()?;
        let beat_len = self.beat_ticks()?;
        let bar = tick / bar_len;
        let rem_bar = tick % bar_len;
        let beat_in_bar = (rem_bar / beat_len) as u8;
        let tick_in_beat = rem_bar % beat_len;
        Ok(TransportPosition {
            tick,
            bar,
            beat_in_bar,
            tick_in_beat,
        })
    }

    pub fn display_zh(self) -> String {
        format!("{}/{} 拍", self.numerator, self.denominator)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportPosition {
    pub tick: u64,
    pub bar: u64,
    pub beat_in_bar: u8,
    pub tick_in_beat: u64,
}

impl TransportPosition {
    pub fn display_zh(self) -> String {
        format!(
            "第 {} 小节 第 {} 拍 + {} 刻",
            self.bar.saturating_add(1),
            u16::from(self.beat_in_bar).saturating_add(1),
            self.tick_in_beat
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchQuantization {
    Global,
    None,
    Bar,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    MultiBar(u8),
}

impl LaunchQuantization {
    pub fn validate(self) -> Result<(), LaunchMatrixError> {
        if let Self::MultiBar(bars) = self
            && !(MIN_MULTI_BAR..=MAX_MULTI_BAR).contains(&bars)
        {
            return Err(LaunchMatrixError::InvalidMultiBarCount { bars });
        }
        Ok(())
    }

    pub fn validate_as_global(self) -> Result<(), LaunchMatrixError> {
        if self == Self::Global {
            return Err(LaunchMatrixError::GlobalQuantizationRecursive);
        }
        self.validate()
    }

    pub fn resolve_with_global(
        self,
        global: LaunchQuantization,
    ) -> Result<LaunchQuantization, LaunchMatrixError> {
        self.validate()?;
        global.validate_as_global()?;
        match self {
            Self::Global => Ok(global),
            other => Ok(other),
        }
    }

    pub fn grid_ticks(
        self,
        sig: TimeSignature,
        global: LaunchQuantization,
    ) -> Result<Option<u64>, LaunchMatrixError> {
        sig.validate()?;
        let effective = self.resolve_with_global(global)?;
        match effective {
            Self::Global => Err(LaunchMatrixError::GlobalQuantizationRecursive),
            Self::None => Ok(None),
            Self::Bar => Ok(Some(sig.bar_ticks()?)),
            Self::Half => Ok(Some(TICKS_PER_QUARTER.checked_mul(2).ok_or(
                LaunchMatrixError::TickOverflow {
                    context: "二分音符量化计算",
                },
            )?)),
            Self::Quarter => Ok(Some(TICKS_PER_QUARTER)),
            Self::Eighth => Ok(Some(TICKS_PER_QUARTER / 2)),
            Self::Sixteenth => Ok(Some(TICKS_PER_QUARTER / 4)),
            Self::MultiBar(bars) => {
                let bar_len = sig.bar_ticks()?;
                let total = bar_len.checked_mul(u64::from(bars)).ok_or(
                    LaunchMatrixError::TickOverflow {
                        context: "多小节量化计算",
                    },
                )?;
                Ok(Some(total))
            }
        }
    }

    pub fn next_launch_tick(
        self,
        current_tick: u64,
        sig: TimeSignature,
        global: LaunchQuantization,
        allow_current_boundary: bool,
    ) -> Result<u64, LaunchMatrixError> {
        let maybe_step = self.grid_ticks(sig, global)?;
        match maybe_step {
            None => Ok(current_tick),
            Some(step) => {
                let remainder = current_tick % step;
                if remainder == 0 && allow_current_boundary {
                    return Ok(current_tick);
                }
                let quotient = current_tick / step;
                let next_index =
                    quotient
                        .checked_add(1)
                        .ok_or(LaunchMatrixError::TickOverflow {
                            context: "量化网格索引递增",
                        })?;
                next_index
                    .checked_mul(step)
                    .ok_or(LaunchMatrixError::TickOverflow {
                        context: "下一量化触发时刻计算",
                    })
            }
        }
    }

    pub fn label_zh(self) -> String {
        match self {
            Self::Global => "跟随全局量化".to_string(),
            Self::None => "无量化（立即触发）".to_string(),
            Self::Bar => "1 小节".to_string(),
            Self::Half => "二分音符".to_string(),
            Self::Quarter => "四分音符".to_string(),
            Self::Eighth => "八分音符".to_string(),
            Self::Sixteenth => "十六分音符".to_string(),
            Self::MultiBar(bars) => format!("{bars} 小节"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

impl LaunchMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Trigger => "单次触发",
            Self::Gate => "门控按住",
            Self::Toggle => "开关切换",
            Self::Repeat => "按住连发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchInputAction {
    Press,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoSpec {
    pub enabled: bool,
    pub preserve_loop_phase: bool,
    pub anchor_offset_ticks: u64,
}

impl LegatoSpec {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            preserve_loop_phase: true,
            anchor_offset_ticks: 0,
        }
    }

    pub fn enabled_default() -> Self {
        Self {
            enabled: true,
            preserve_loop_phase: true,
            anchor_offset_ticks: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegatoPhaseResult {
    pub target_start_tick: u64,
    pub source_elapsed_ticks: u64,
    pub wrapped_loops: u64,
    pub clamped_to_end: bool,
}

pub fn compute_legato_start_offset(
    source_playhead_tick: u64,
    target_clip_length_ticks: u64,
    target_loop_enabled: bool,
    legato: LegatoSpec,
) -> Result<LegatoPhaseResult, LaunchMatrixError> {
    if target_clip_length_ticks == 0 {
        return Err(LaunchMatrixError::InvalidClipLength {
            track_id: 0,
            scene_index: 0,
        });
    }
    if !legato.enabled {
        let anchor = if target_loop_enabled {
            legato.anchor_offset_ticks % target_clip_length_ticks
        } else {
            legato.anchor_offset_ticks.min(target_clip_length_ticks)
        };
        return Ok(LegatoPhaseResult {
            target_start_tick: anchor,
            source_elapsed_ticks: source_playhead_tick,
            wrapped_loops: 0,
            clamped_to_end: !target_loop_enabled && anchor >= target_clip_length_ticks,
        });
    }
    let combined = source_playhead_tick
        .checked_add(legato.anchor_offset_ticks)
        .ok_or(LaunchMatrixError::TickOverflow {
            context: "连奏相位偏移叠加",
        })?;
    if target_loop_enabled && legato.preserve_loop_phase {
        let wrapped_loops = combined / target_clip_length_ticks;
        let target_start_tick = combined % target_clip_length_ticks;
        Ok(LegatoPhaseResult {
            target_start_tick,
            source_elapsed_ticks: source_playhead_tick,
            wrapped_loops,
            clamped_to_end: false,
        })
    } else if combined >= target_clip_length_ticks {
        Ok(LegatoPhaseResult {
            target_start_tick: target_clip_length_ticks,
            source_elapsed_ticks: source_playhead_tick,
            wrapped_loops: 0,
            clamped_to_end: true,
        })
    } else {
        Ok(LegatoPhaseResult {
            target_start_tick: combined,
            source_elapsed_ticks: source_playhead_tick,
            wrapped_loops: 0,
            clamped_to_end: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowActionKind {
    None,
    Stop,
    PlayAgain,
    Next,
    Prev,
    First,
    Last,
    DeterministicRandom,
    Other,
    JumpToScene(u16),
}

impl FollowActionKind {
    pub fn label_zh(self) -> String {
        match self {
            Self::None => "无动作".to_string(),
            Self::Stop => "停止播放".to_string(),
            Self::PlayAgain => "重播当前片段".to_string(),
            Self::Next => "播放下一片段".to_string(),
            Self::Prev => "播放上一片段".to_string(),
            Self::First => "播放首个片段".to_string(),
            Self::Last => "播放末尾片段".to_string(),
            Self::DeterministicRandom => "确定性随机片段".to_string(),
            Self::Other => "确定性其他片段".to_string(),
            Self::JumpToScene(scene) => format!("跳转至场景 {scene}"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionBranch {
    pub action: FollowActionKind,
    pub weight: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionSpec {
    pub enabled: bool,
    pub trigger_after_ticks: u64,
    pub primary: FollowActionBranch,
    pub secondary: FollowActionBranch,
    pub seed: u64,
}

impl FollowActionSpec {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            trigger_after_ticks: 0,
            primary: FollowActionBranch {
                action: FollowActionKind::None,
                weight: 1,
            },
            secondary: FollowActionBranch {
                action: FollowActionKind::None,
                weight: 0,
            },
            seed: 1,
        }
    }

    pub fn validate(&self) -> Result<(), LaunchMatrixError> {
        if !self.enabled {
            return Ok(());
        }
        if self.trigger_after_ticks == 0 {
            return Err(LaunchMatrixError::InvalidFollowAction {
                detail: "启用跟随动作时，触发延迟时间刻必须大于 0".to_string(),
            });
        }
        let total_weight = u32::from(self.primary.weight) + u32::from(self.secondary.weight);
        if total_weight == 0 {
            return Err(LaunchMatrixError::InvalidFollowAction {
                detail: "启用跟随动作时，主备分支概率权重之和必须大于 0".to_string(),
            });
        }
        Ok(())
    }

    pub fn choose_branch_action(
        &self,
        track_id: u16,
        scene_index: u16,
        step: u64,
    ) -> FollowActionKind {
        let total_weight = u64::from(self.primary.weight) + u64::from(self.secondary.weight);
        if total_weight == 0 {
            return FollowActionKind::None;
        }
        let roll = splitmix64_mix(self.seed, track_id, scene_index, step, 0) % total_weight;
        if roll < u64::from(self.primary.weight) {
            self.primary.action
        } else {
            self.secondary.action
        }
    }
}

fn splitmix64_mix(seed: u64, track_id: u16, scene_index: u16, step: u64, salt: u64) -> u64 {
    let lane = (u64::from(track_id) << 32) ^ (u64::from(scene_index) << 16) ^ salt;
    let mut state = seed
        .wrapping_add(step.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(lane)
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    state = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    state ^ (state >> 31)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackExclusivityPolicy {
    SingleActiveClip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteGroupMode {
    ExclusiveChoke,
    LinkedMuteToggle,
}

impl MuteGroupMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExclusiveChoke => "编组互斥切断",
            Self::LinkedMuteToggle => "编组联动静音",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuteGroupSpec {
    pub group_id: u16,
    pub name: String,
    pub mode: MuteGroupMode,
    pub muted: bool,
    pub member_tracks: BTreeSet<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSlotSpec {
    pub track_id: u16,
    pub scene_index: u16,
    pub name: String,
    pub length_ticks: u64,
    pub loop_enabled: bool,
    pub quantization: LaunchQuantization,
    pub launch_mode: LaunchMode,
    pub legato: LegatoSpec,
    pub follow_action: FollowActionSpec,
    pub stop_button_enabled: bool,
}

impl ClipSlotSpec {
    pub fn new(
        track_id: u16,
        scene_index: u16,
        name: impl Into<String>,
        length_ticks: u64,
    ) -> Result<Self, LaunchMatrixError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(LaunchMatrixError::EmptyName { entity: "片段" });
        }
        if length_ticks == 0 {
            return Err(LaunchMatrixError::InvalidClipLength {
                track_id,
                scene_index,
            });
        }
        Ok(Self {
            track_id,
            scene_index,
            name,
            length_ticks,
            loop_enabled: true,
            quantization: LaunchQuantization::Global,
            launch_mode: LaunchMode::Trigger,
            legato: LegatoSpec::disabled(),
            follow_action: FollowActionSpec::disabled(),
            stop_button_enabled: true,
        })
    }

    pub fn validate(&self) -> Result<(), LaunchMatrixError> {
        if self.name.trim().is_empty() {
            return Err(LaunchMatrixError::EmptyName { entity: "片段" });
        }
        if self.length_ticks == 0 {
            return Err(LaunchMatrixError::InvalidClipLength {
                track_id: self.track_id,
                scene_index: self.scene_index,
            });
        }
        self.quantization.validate()?;
        self.follow_action.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneSpec {
    pub scene_index: u16,
    pub name: String,
    pub tempo_bpm_x100: Option<u32>,
    pub time_signature_override: Option<TimeSignature>,
    pub quantization_override: Option<LaunchQuantization>,
}

impl SceneSpec {
    pub fn new(scene_index: u16, name: impl Into<String>) -> Result<Self, LaunchMatrixError> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(LaunchMatrixError::EmptyName { entity: "场景" });
        }
        Ok(Self {
            scene_index,
            name,
            tempo_bpm_x100: None,
            time_signature_override: None,
            quantization_override: None,
        })
    }

    pub fn validate(&self) -> Result<(), LaunchMatrixError> {
        if self.name.trim().is_empty() {
            return Err(LaunchMatrixError::EmptyName { entity: "场景" });
        }
        if let Some(tempo) = self.tempo_bpm_x100
            && !(2000..=99900).contains(&tempo)
        {
            return Err(LaunchMatrixError::InvalidTempoBpm {
                tempo_bpm_x100: tempo,
            });
        }
        if let Some(sig) = self.time_signature_override {
            sig.validate()?;
        }
        if let Some(q) = self.quantization_override {
            q.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueuedCommandKind {
    LaunchClip { scene_index: u16, use_legato: bool },
    StopTrack,
    RepeatTrigger { scene_index: u16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedTrackCommand {
    pub track_id: u16,
    pub execute_at_tick: u64,
    pub kind: QueuedCommandKind,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackRuntimeState {
    pub track_id: u16,
    pub active_scene: Option<u16>,
    pub active_start_tick: u64,
    pub active_playhead_offset_ticks: u64,
    pub active_follow_step: u64,
    pub next_follow_action_tick: Option<u64>,
    pub queued_command: Option<QueuedTrackCommand>,
    pub holding_scene: Option<u16>,
}

impl TrackRuntimeState {
    fn new(track_id: u16) -> Self {
        Self {
            track_id,
            active_scene: None,
            active_start_tick: 0,
            active_playhead_offset_ticks: 0,
            active_follow_step: 0,
            next_follow_action_tick: None,
            queued_command: None,
            holding_scene: None,
        }
    }

    pub fn current_playhead_ticks(&self, now_tick: u64) -> u64 {
        let elapsed = now_tick.saturating_sub(self.active_start_tick);
        self.active_playhead_offset_ticks.saturating_add(elapsed)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MatrixScheduleEvent {
    ClipLaunched {
        track_id: u16,
        scene_index: u16,
        at_tick: u64,
        playhead_offset_ticks: u64,
        legato_applied: bool,
        reason_zh: String,
    },
    ClipStopped {
        track_id: u16,
        scene_index: u16,
        at_tick: u64,
        reason_zh: String,
    },
    MuteGroupChoked {
        group_id: u16,
        source_track_id: u16,
        choked_track_id: u16,
        choked_scene_index: u16,
        at_tick: u64,
        reason_zh: String,
    },
    FollowActionEvaluated {
        track_id: u16,
        from_scene_index: u16,
        chosen_action: FollowActionKind,
        target_scene_index: Option<u16>,
        scheduled_at_tick: u64,
        reason_zh: String,
    },
    SceneTriggered {
        scene_index: u16,
        at_tick: u64,
        affected_tracks: Vec<u16>,
        reason_zh: String,
    },
    LaunchBlockedByMuteGroup {
        group_id: u16,
        track_id: u16,
        scene_index: u16,
        at_tick: u64,
        reason_zh: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixDiagnosticSnapshot {
    pub current_tick: u64,
    pub position_zh: String,
    pub time_signature_zh: String,
    pub global_quantization_zh: String,
    pub track_count: usize,
    pub scene_count: usize,
    pub clip_count: usize,
    pub active_clip_count: usize,
    pub queued_command_count: usize,
    pub mute_group_count: usize,
    pub event_log_count: usize,
}

#[derive(Debug, Clone)]
pub struct SessionLaunchMatrix {
    time_signature: TimeSignature,
    global_quantization: LaunchQuantization,
    exclusivity_policy: TrackExclusivityPolicy,
    tracks: BTreeSet<u16>,
    scenes: BTreeMap<u16, SceneSpec>,
    slots: BTreeMap<(u16, u16), ClipSlotSpec>,
    mute_groups: BTreeMap<u16, MuteGroupSpec>,
    current_tick: u64,
    track_states: BTreeMap<u16, TrackRuntimeState>,
    event_log: Vec<MatrixScheduleEvent>,
}

impl SessionLaunchMatrix {
    pub fn new(
        time_signature: TimeSignature,
        global_quantization: LaunchQuantization,
    ) -> Result<Self, LaunchMatrixError> {
        time_signature.validate()?;
        global_quantization.validate_as_global()?;
        Ok(Self {
            time_signature,
            global_quantization,
            exclusivity_policy: TrackExclusivityPolicy::SingleActiveClip,
            tracks: BTreeSet::new(),
            scenes: BTreeMap::new(),
            slots: BTreeMap::new(),
            mute_groups: BTreeMap::new(),
            current_tick: 0,
            track_states: BTreeMap::new(),
            event_log: Vec::new(),
        })
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn time_signature(&self) -> TimeSignature {
        self.time_signature
    }

    pub fn global_quantization(&self) -> LaunchQuantization {
        self.global_quantization
    }

    pub fn exclusivity_policy(&self) -> TrackExclusivityPolicy {
        self.exclusivity_policy
    }

    pub fn set_time_signature(&mut self, sig: TimeSignature) -> Result<(), LaunchMatrixError> {
        sig.validate()?;
        self.time_signature = sig;
        Ok(())
    }

    pub fn set_global_quantization(
        &mut self,
        quantization: LaunchQuantization,
    ) -> Result<(), LaunchMatrixError> {
        quantization.validate_as_global()?;
        self.global_quantization = quantization;
        Ok(())
    }

    pub fn register_track(&mut self, track_id: u16) {
        self.tracks.insert(track_id);
        self.track_states
            .entry(track_id)
            .or_insert_with(|| TrackRuntimeState::new(track_id));
    }

    pub fn register_scene(&mut self, scene: SceneSpec) -> Result<(), LaunchMatrixError> {
        scene.validate()?;
        self.scenes.insert(scene.scene_index, scene);
        Ok(())
    }

    pub fn set_clip_slot(&mut self, clip: ClipSlotSpec) -> Result<(), LaunchMatrixError> {
        clip.validate()?;
        if !self.tracks.contains(&clip.track_id) {
            return Err(LaunchMatrixError::TrackNotFound {
                track_id: clip.track_id,
            });
        }
        if !self.scenes.contains_key(&clip.scene_index) {
            return Err(LaunchMatrixError::SceneNotFound {
                scene_index: clip.scene_index,
            });
        }
        self.slots.insert((clip.track_id, clip.scene_index), clip);
        Ok(())
    }

    pub fn register_mute_group(&mut self, group: MuteGroupSpec) -> Result<(), LaunchMatrixError> {
        if group.name.trim().is_empty() {
            return Err(LaunchMatrixError::EmptyName {
                entity: "静音编组"
            });
        }
        for track_id in &group.member_tracks {
            if !self.tracks.contains(track_id) {
                return Err(LaunchMatrixError::TrackNotFound {
                    track_id: *track_id,
                });
            }
        }
        self.mute_groups.insert(group.group_id, group);
        Ok(())
    }

    pub fn set_mute_group_muted(
        &mut self,
        group_id: u16,
        muted: bool,
    ) -> Result<Vec<MatrixScheduleEvent>, LaunchMatrixError> {
        let Some(group) = self.mute_groups.get_mut(&group_id) else {
            return Err(LaunchMatrixError::MuteGroupNotFound { group_id });
        };
        group.muted = muted;
        let members: Vec<u16> = group.member_tracks.iter().copied().collect();
        let mode = group.mode;
        let group_name = group.name.clone();
        let mut emitted = Vec::new();
        if muted && mode == MuteGroupMode::LinkedMuteToggle {
            for track_id in members {
                if let Some(state) = self.track_states.get_mut(&track_id) {
                    state.queued_command = None;
                    state.holding_scene = None;
                    if let Some(active_scene) = state.active_scene.take() {
                        state.next_follow_action_tick = None;
                        let ev = MatrixScheduleEvent::ClipStopped {
                            track_id,
                            scene_index: active_scene,
                            at_tick: self.current_tick,
                            reason_zh: format!(
                                "静音编组“{group_name}”开启联动静音，立即停止轨道 {track_id} 片段"
                            ),
                        };
                        self.push_event(ev.clone());
                        emitted.push(ev);
                    }
                }
            }
        }
        Ok(emitted)
    }

    pub fn track_state(&self, track_id: u16) -> Option<&TrackRuntimeState> {
        self.track_states.get(&track_id)
    }

    pub fn event_log(&self) -> &[MatrixScheduleEvent] {
        &self.event_log
    }

    pub fn validate_all(&self) -> Result<(), LaunchMatrixError> {
        self.time_signature.validate()?;
        self.global_quantization.validate_as_global()?;
        for scene in self.scenes.values() {
            scene.validate()?;
        }
        for slot in self.slots.values() {
            slot.validate()?;
            if !self.tracks.contains(&slot.track_id) {
                return Err(LaunchMatrixError::TrackNotFound {
                    track_id: slot.track_id,
                });
            }
            if !self.scenes.contains_key(&slot.scene_index) {
                return Err(LaunchMatrixError::SceneNotFound {
                    scene_index: slot.scene_index,
                });
            }
        }
        for group in self.mute_groups.values() {
            if group.name.trim().is_empty() {
                return Err(LaunchMatrixError::EmptyName {
                    entity: "静音编组"
                });
            }
            for track_id in &group.member_tracks {
                if !self.tracks.contains(track_id) {
                    return Err(LaunchMatrixError::TrackNotFound {
                        track_id: *track_id,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn handle_clip_input(
        &mut self,
        track_id: u16,
        scene_index: u16,
        input: LaunchInputAction,
    ) -> Result<Option<QueuedTrackCommand>, LaunchMatrixError> {
        if !self.tracks.contains(&track_id) {
            return Err(LaunchMatrixError::TrackNotFound { track_id });
        }
        if !self.scenes.contains_key(&scene_index) {
            return Err(LaunchMatrixError::SceneNotFound { scene_index });
        }
        let Some(slot) = self.slots.get(&(track_id, scene_index)).cloned() else {
            return match input {
                LaunchInputAction::Press => {
                    let cmd = self.queue_track_stop(track_id)?;
                    Ok(Some(cmd))
                }
                LaunchInputAction::Release => Ok(None),
            };
        };

        let execute_at = slot.quantization.next_launch_tick(
            self.current_tick,
            self.time_signature,
            self.global_quantization,
            true,
        )?;

        let active_scene = self
            .track_states
            .get(&track_id)
            .and_then(|st| st.active_scene);
        let holding_scene = self
            .track_states
            .get(&track_id)
            .and_then(|st| st.holding_scene);

        match (slot.launch_mode, input) {
            (LaunchMode::Trigger, LaunchInputAction::Press) => {
                let cmd = QueuedTrackCommand {
                    track_id,
                    execute_at_tick: execute_at,
                    kind: QueuedCommandKind::LaunchClip {
                        scene_index,
                        use_legato: slot.legato.enabled,
                    },
                    reason_zh: format!(
                        "单次触发模式排程片段“{}”（{}）",
                        slot.name,
                        slot.quantization.label_zh()
                    ),
                };
                if let Some(st) = self.track_states.get_mut(&track_id) {
                    st.queued_command = Some(cmd.clone());
                }
                Ok(Some(cmd))
            }
            (LaunchMode::Trigger, LaunchInputAction::Release) => Ok(None),
            (LaunchMode::Gate, LaunchInputAction::Press) => {
                let cmd = QueuedTrackCommand {
                    track_id,
                    execute_at_tick: execute_at,
                    kind: QueuedCommandKind::LaunchClip {
                        scene_index,
                        use_legato: slot.legato.enabled,
                    },
                    reason_zh: format!("门控按住模式按下，排程启动片段“{}”", slot.name),
                };
                if let Some(st) = self.track_states.get_mut(&track_id) {
                    st.holding_scene = Some(scene_index);
                    st.queued_command = Some(cmd.clone());
                }
                Ok(Some(cmd))
            }
            (LaunchMode::Gate, LaunchInputAction::Release) => {
                if holding_scene != Some(scene_index) {
                    return Ok(None);
                }
                let stop_tick = slot.quantization.next_launch_tick(
                    self.current_tick,
                    self.time_signature,
                    self.global_quantization,
                    true,
                )?;
                let cmd = QueuedTrackCommand {
                    track_id,
                    execute_at_tick: stop_tick,
                    kind: QueuedCommandKind::StopTrack,
                    reason_zh: format!("门控按住模式松开，排程停止片段“{}”", slot.name),
                };
                if let Some(st) = self.track_states.get_mut(&track_id) {
                    st.holding_scene = None;
                    st.queued_command = Some(cmd.clone());
                }
                Ok(Some(cmd))
            }
            (LaunchMode::Toggle, LaunchInputAction::Press) => {
                let cmd = if active_scene == Some(scene_index) {
                    QueuedTrackCommand {
                        track_id,
                        execute_at_tick: execute_at,
                        kind: QueuedCommandKind::StopTrack,
                        reason_zh: format!("开关切换模式再次按下，排程停止片段“{}”", slot.name),
                    }
                } else {
                    QueuedTrackCommand {
                        track_id,
                        execute_at_tick: execute_at,
                        kind: QueuedCommandKind::LaunchClip {
                            scene_index,
                            use_legato: slot.legato.enabled,
                        },
                        reason_zh: format!("开关切换模式按下，排程启动片段“{}”", slot.name),
                    }
                };
                if let Some(st) = self.track_states.get_mut(&track_id) {
                    st.queued_command = Some(cmd.clone());
                }
                Ok(Some(cmd))
            }
            (LaunchMode::Toggle, LaunchInputAction::Release) => Ok(None),
            (LaunchMode::Repeat, LaunchInputAction::Press) => {
                let cmd = QueuedTrackCommand {
                    track_id,
                    execute_at_tick: execute_at,
                    kind: QueuedCommandKind::RepeatTrigger { scene_index },
                    reason_zh: format!("按住连发模式按下，排程周期触发片段“{}”", slot.name),
                };
                if let Some(st) = self.track_states.get_mut(&track_id) {
                    st.holding_scene = Some(scene_index);
                    st.queued_command = Some(cmd.clone());
                }
                Ok(Some(cmd))
            }
            (LaunchMode::Repeat, LaunchInputAction::Release) => {
                if holding_scene != Some(scene_index) {
                    return Ok(None);
                }
                let stop_tick = slot.quantization.next_launch_tick(
                    self.current_tick,
                    self.time_signature,
                    self.global_quantization,
                    true,
                )?;
                let cmd = QueuedTrackCommand {
                    track_id,
                    execute_at_tick: stop_tick,
                    kind: QueuedCommandKind::StopTrack,
                    reason_zh: format!("按住连发模式松开，终止周期触发并排程停止“{}”", slot.name),
                };
                if let Some(st) = self.track_states.get_mut(&track_id) {
                    st.holding_scene = None;
                    st.queued_command = Some(cmd.clone());
                }
                Ok(Some(cmd))
            }
        }
    }

    pub fn queue_track_stop(
        &mut self,
        track_id: u16,
    ) -> Result<QueuedTrackCommand, LaunchMatrixError> {
        if !self.tracks.contains(&track_id) {
            return Err(LaunchMatrixError::TrackNotFound { track_id });
        }
        let execute_at = self.global_quantization.next_launch_tick(
            self.current_tick,
            self.time_signature,
            self.global_quantization,
            true,
        )?;
        let cmd = QueuedTrackCommand {
            track_id,
            execute_at_tick: execute_at,
            kind: QueuedCommandKind::StopTrack,
            reason_zh: format!("手动排程停止轨道 {track_id}"),
        };
        if let Some(st) = self.track_states.get_mut(&track_id) {
            st.holding_scene = None;
            st.queued_command = Some(cmd.clone());
        }
        Ok(cmd)
    }

    pub fn trigger_scene(
        &mut self,
        scene_index: u16,
    ) -> Result<Vec<QueuedTrackCommand>, LaunchMatrixError> {
        let Some(scene) = self.scenes.get(&scene_index).cloned() else {
            return Err(LaunchMatrixError::SceneNotFound { scene_index });
        };
        let scene_sig = scene.time_signature_override.unwrap_or(self.time_signature);
        let scene_quant = scene
            .quantization_override
            .unwrap_or(LaunchQuantization::Global);
        let mut commands = Vec::new();
        let mut affected_tracks = Vec::new();
        let track_ids: Vec<u16> = self.tracks.iter().copied().collect();

        for track_id in track_ids {
            if let Some(slot) = self.slots.get(&(track_id, scene_index)).cloned() {
                let effective_q = if scene.quantization_override.is_some() {
                    scene_quant
                } else {
                    slot.quantization
                };
                let execute_at = effective_q.next_launch_tick(
                    self.current_tick,
                    scene_sig,
                    self.global_quantization,
                    true,
                )?;
                let cmd = QueuedTrackCommand {
                    track_id,
                    execute_at_tick: execute_at,
                    kind: QueuedCommandKind::LaunchClip {
                        scene_index,
                        use_legato: slot.legato.enabled,
                    },
                    reason_zh: format!(
                        "触发场景“{}”，排程轨道 {track_id} 片段“{}”",
                        scene.name, slot.name
                    ),
                };
                if let Some(st) = self.track_states.get_mut(&track_id) {
                    st.queued_command = Some(cmd.clone());
                }
                affected_tracks.push(track_id);
                commands.push(cmd);
            } else {
                let execute_at = scene_quant.next_launch_tick(
                    self.current_tick,
                    scene_sig,
                    self.global_quantization,
                    true,
                )?;
                let has_active = self
                    .track_states
                    .get(&track_id)
                    .and_then(|st| st.active_scene)
                    .is_some();
                if has_active {
                    let cmd = QueuedTrackCommand {
                        track_id,
                        execute_at_tick: execute_at,
                        kind: QueuedCommandKind::StopTrack,
                        reason_zh: format!(
                            "触发场景“{}”，轨道 {track_id} 为空槽位，排程停止",
                            scene.name
                        ),
                    };
                    if let Some(st) = self.track_states.get_mut(&track_id) {
                        st.queued_command = Some(cmd.clone());
                    }
                    affected_tracks.push(track_id);
                    commands.push(cmd);
                }
            }
        }

        let scene_ev = MatrixScheduleEvent::SceneTriggered {
            scene_index,
            at_tick: self.current_tick,
            affected_tracks,
            reason_zh: format!("已排程整行场景“{}”触发", scene.name),
        };
        self.push_event(scene_ev);
        Ok(commands)
    }

    pub fn advance_to(
        &mut self,
        target_tick: u64,
    ) -> Result<Vec<MatrixScheduleEvent>, LaunchMatrixError> {
        if target_tick < self.current_tick {
            return Err(LaunchMatrixError::TimeMovedBackward {
                current_tick: self.current_tick,
                target_tick,
            });
        }
        let mut emitted = Vec::new();
        loop {
            let Some(next_tick) = self.next_pending_event_tick(target_tick) else {
                break;
            };
            self.current_tick = next_tick;
            self.execute_due_commands_at(next_tick, &mut emitted)?;
            self.execute_due_follow_actions_at(next_tick, &mut emitted)?;
        }
        self.current_tick = target_tick;
        Ok(emitted)
    }

    fn next_pending_event_tick(&self, upper_bound: u64) -> Option<u64> {
        let mut earliest: Option<u64> = None;
        for state in self.track_states.values() {
            if let Some(cmd) = &state.queued_command
                && cmd.execute_at_tick <= upper_bound
            {
                earliest = Some(match earliest {
                    Some(cur) => cur.min(cmd.execute_at_tick),
                    None => cmd.execute_at_tick,
                });
            }
            if let Some(follow_tick) = state.next_follow_action_tick
                && follow_tick <= upper_bound
            {
                earliest = Some(match earliest {
                    Some(cur) => cur.min(follow_tick),
                    None => follow_tick,
                });
            }
        }
        earliest
    }

    fn execute_due_commands_at(
        &mut self,
        at_tick: u64,
        emitted: &mut Vec<MatrixScheduleEvent>,
    ) -> Result<(), LaunchMatrixError> {
        let track_ids: Vec<u16> = self.tracks.iter().copied().collect();
        for track_id in track_ids {
            let due_cmd =
                self.track_states
                    .get_mut(&track_id)
                    .and_then(|st| match &st.queued_command {
                        Some(cmd) if cmd.execute_at_tick <= at_tick => st.queued_command.take(),
                        _ => None,
                    });
            let Some(cmd) = due_cmd else {
                continue;
            };
            match cmd.kind {
                QueuedCommandKind::StopTrack => {
                    self.stop_track_now(track_id, at_tick, cmd.reason_zh, emitted);
                }
                QueuedCommandKind::LaunchClip {
                    scene_index,
                    use_legato,
                } => {
                    self.launch_clip_now(
                        track_id,
                        scene_index,
                        at_tick,
                        use_legato,
                        cmd.reason_zh,
                        emitted,
                    )?;
                }
                QueuedCommandKind::RepeatTrigger { scene_index } => {
                    self.launch_clip_now(
                        track_id,
                        scene_index,
                        at_tick,
                        false,
                        cmd.reason_zh,
                        emitted,
                    )?;
                    let still_holding = self
                        .track_states
                        .get(&track_id)
                        .and_then(|st| st.holding_scene)
                        == Some(scene_index);
                    if still_holding
                        && let Some(slot) = self.slots.get(&(track_id, scene_index)).cloned()
                    {
                        let next_repeat = slot.quantization.next_launch_tick(
                            at_tick,
                            self.time_signature,
                            self.global_quantization,
                            false,
                        )?;
                        if next_repeat > at_tick
                            && let Some(st) = self.track_states.get_mut(&track_id)
                        {
                            st.queued_command = Some(QueuedTrackCommand {
                                track_id,
                                execute_at_tick: next_repeat,
                                kind: QueuedCommandKind::RepeatTrigger { scene_index },
                                reason_zh: format!("按住连发模式续排下一次触发“{}”", slot.name),
                            });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn execute_due_follow_actions_at(
        &mut self,
        at_tick: u64,
        emitted: &mut Vec<MatrixScheduleEvent>,
    ) -> Result<(), LaunchMatrixError> {
        let track_ids: Vec<u16> = self.tracks.iter().copied().collect();
        for track_id in track_ids {
            let due_info = self.track_states.get(&track_id).and_then(|st| {
                if st.next_follow_action_tick == Some(at_tick) {
                    st.active_scene.map(|scene| (scene, st.active_follow_step))
                } else {
                    None
                }
            });
            let Some((from_scene, step)) = due_info else {
                continue;
            };
            if let Some(st) = self.track_states.get_mut(&track_id) {
                st.next_follow_action_tick = None;
            }
            let Some(slot) = self.slots.get(&(track_id, from_scene)).cloned() else {
                continue;
            };
            if !slot.follow_action.enabled {
                continue;
            }

            let chosen = slot
                .follow_action
                .choose_branch_action(track_id, from_scene, step);
            let track_scenes = self.collect_track_scenes(track_id);
            let (target_scene, resolved_reason) = self.resolve_follow_target(
                track_id,
                from_scene,
                chosen,
                &track_scenes,
                slot.follow_action.seed,
                step,
            );

            let eval_ev = MatrixScheduleEvent::FollowActionEvaluated {
                track_id,
                from_scene_index: from_scene,
                chosen_action: chosen,
                target_scene_index: target_scene,
                scheduled_at_tick: at_tick,
                reason_zh: resolved_reason.clone(),
            };
            self.push_event(eval_ev.clone());
            emitted.push(eval_ev);

            if let Some(st) = self.track_states.get_mut(&track_id) {
                st.active_follow_step = st.active_follow_step.saturating_add(1);
            }

            match chosen {
                FollowActionKind::None => {}
                FollowActionKind::Stop => {
                    self.stop_track_now(track_id, at_tick, resolved_reason, emitted);
                }
                _ => {
                    if let Some(next_scene) = target_scene {
                        let use_legato = self
                            .slots
                            .get(&(track_id, next_scene))
                            .map(|target| target.legato.enabled)
                            .unwrap_or(false);
                        self.launch_clip_now(
                            track_id,
                            next_scene,
                            at_tick,
                            use_legato,
                            resolved_reason,
                            emitted,
                        )?;
                    } else {
                        self.stop_track_now(track_id, at_tick, resolved_reason, emitted);
                    }
                }
            }
        }
        Ok(())
    }

    fn collect_track_scenes(&self, track_id: u16) -> Vec<u16> {
        self.slots
            .keys()
            .filter_map(|&(t, s)| if t == track_id { Some(s) } else { None })
            .collect()
    }

    fn resolve_follow_target(
        &self,
        track_id: u16,
        from_scene: u16,
        action: FollowActionKind,
        track_scenes: &[u16],
        seed: u64,
        step: u64,
    ) -> (Option<u16>, String) {
        match action {
            FollowActionKind::None => (None, "跟随动作为无动作，维持当前播放".to_string()),
            FollowActionKind::Stop => (None, "跟随动作触发停止当前轨道".to_string()),
            FollowActionKind::PlayAgain => (
                Some(from_scene),
                format!("跟随动作重播当前场景 {from_scene} 片段"),
            ),
            FollowActionKind::First => match track_scenes.first().copied() {
                Some(first) => (
                    Some(first),
                    format!("跟随动作跳转至轨道首个片段场景 {first}"),
                ),
                None => (None, "轨道无可用片段，跟随动作回退为停止".to_string()),
            },
            FollowActionKind::Last => match track_scenes.last().copied() {
                Some(last) => (Some(last), format!("跟随动作跳转至轨道末尾片段场景 {last}")),
                None => (None, "轨道无可用片段，跟随动作回退为停止".to_string()),
            },
            FollowActionKind::Next => {
                let next = track_scenes
                    .iter()
                    .copied()
                    .find(|&s| s > from_scene)
                    .or_else(|| track_scenes.first().copied());
                match next {
                    Some(target) => (Some(target), format!("跟随动作顺延至下一片段场景 {target}")),
                    None => (None, "轨道无下一片段，跟随动作回退为停止".to_string()),
                }
            }
            FollowActionKind::Prev => {
                let prev = track_scenes
                    .iter()
                    .rev()
                    .copied()
                    .find(|&s| s < from_scene)
                    .or_else(|| track_scenes.last().copied());
                match prev {
                    Some(target) => (Some(target), format!("跟随动作回退至上一片段场景 {target}")),
                    None => (None, "轨道无上一片段，跟随动作回退为停止".to_string()),
                }
            }
            FollowActionKind::DeterministicRandom => {
                if track_scenes.is_empty() {
                    return (None, "轨道无候选片段，确定性随机回退为停止".to_string());
                }
                let idx = (splitmix64_mix(seed, track_id, from_scene, step, 1)
                    % (track_scenes.len() as u64)) as usize;
                let target = track_scenes[idx];
                (
                    Some(target),
                    format!("跟随动作确定性随机选中场景 {target} 片段"),
                )
            }
            FollowActionKind::Other => {
                let others: Vec<u16> = track_scenes
                    .iter()
                    .copied()
                    .filter(|&s| s != from_scene)
                    .collect();
                if others.is_empty() {
                    return (
                        None,
                        "轨道仅存在当前片段，无其他候选片段，跟随动作回退为停止".to_string(),
                    );
                }
                let idx = (splitmix64_mix(seed, track_id, from_scene, step, 2)
                    % (others.len() as u64)) as usize;
                let target = others[idx];
                (
                    Some(target),
                    format!("跟随动作确定性选中其他片段场景 {target}"),
                )
            }
            FollowActionKind::JumpToScene(target) => {
                if self.slots.contains_key(&(track_id, target)) {
                    (
                        Some(target),
                        format!("跟随动作定向跳转至场景 {target} 片段"),
                    )
                } else {
                    (
                        None,
                        format!("跟随动作目标场景 {target} 无片段，自动停止当前轨道"),
                    )
                }
            }
        }
    }

    fn stop_track_now(
        &mut self,
        track_id: u16,
        at_tick: u64,
        reason_zh: String,
        emitted: &mut Vec<MatrixScheduleEvent>,
    ) {
        if let Some(st) = self.track_states.get_mut(&track_id)
            && let Some(prev_scene) = st.active_scene.take()
        {
            st.next_follow_action_tick = None;
            let ev = MatrixScheduleEvent::ClipStopped {
                track_id,
                scene_index: prev_scene,
                at_tick,
                reason_zh,
            };
            self.push_event(ev.clone());
            emitted.push(ev);
        }
    }

    fn launch_clip_now(
        &mut self,
        track_id: u16,
        scene_index: u16,
        at_tick: u64,
        use_legato: bool,
        reason_zh: String,
        emitted: &mut Vec<MatrixScheduleEvent>,
    ) -> Result<(), LaunchMatrixError> {
        let Some(slot) = self.slots.get(&(track_id, scene_index)).cloned() else {
            return Ok(());
        };

        if let Some((group_id, group_name)) = self.find_blocking_muted_group(track_id) {
            let blocked_ev = MatrixScheduleEvent::LaunchBlockedByMuteGroup {
                group_id,
                track_id,
                scene_index,
                at_tick,
                reason_zh: format!(
                    "静音编组“{group_name}”处于静音状态，已拦截轨道 {track_id} 片段“{}”触发",
                    slot.name
                ),
            };
            self.push_event(blocked_ev.clone());
            emitted.push(blocked_ev);
            return Ok(());
        }

        let choke_targets = self.collect_choke_targets(track_id);
        for (group_id, group_name, other_track) in choke_targets {
            if let Some(st) = self.track_states.get_mut(&other_track)
                && let Some(choked_scene) = st.active_scene.take()
            {
                st.next_follow_action_tick = None;
                let ev = MatrixScheduleEvent::MuteGroupChoked {
                    group_id,
                    source_track_id: track_id,
                    choked_track_id: other_track,
                    choked_scene_index: choked_scene,
                    at_tick,
                    reason_zh: format!(
                        "静音编组“{group_name}”互斥生效：轨道 {track_id} 触发切断轨道 {other_track} 场景 {choked_scene}"
                    ),
                };
                self.push_event(ev.clone());
                emitted.push(ev);
            }
        }

        let mut playhead_offset = 0;
        let mut legato_applied = false;
        let prev_info = self.track_states.get(&track_id).and_then(|st| {
            st.active_scene
                .map(|prev_scene| (prev_scene, st.current_playhead_ticks(at_tick)))
        });

        if let Some((prev_scene, prev_playhead)) = prev_info {
            if use_legato && slot.legato.enabled {
                let phase = compute_legato_start_offset(
                    prev_playhead,
                    slot.length_ticks,
                    slot.loop_enabled,
                    slot.legato,
                )?;
                playhead_offset = phase.target_start_tick;
                legato_applied = true;
            }
            if self.exclusivity_policy == TrackExclusivityPolicy::SingleActiveClip {
                let stop_ev = MatrixScheduleEvent::ClipStopped {
                    track_id,
                    scene_index: prev_scene,
                    at_tick,
                    reason_zh: format!(
                        "单轨互斥切换：停止原场景 {prev_scene} 片段以启动“{}”",
                        slot.name
                    ),
                };
                self.push_event(stop_ev.clone());
                emitted.push(stop_ev);
            }
        } else if slot.legato.anchor_offset_ticks > 0 {
            let phase = compute_legato_start_offset(
                0,
                slot.length_ticks,
                slot.loop_enabled,
                LegatoSpec {
                    enabled: false,
                    preserve_loop_phase: slot.legato.preserve_loop_phase,
                    anchor_offset_ticks: slot.legato.anchor_offset_ticks,
                },
            )?;
            playhead_offset = phase.target_start_tick;
        }

        let next_follow_tick = if slot.follow_action.enabled {
            Some(
                at_tick
                    .checked_add(slot.follow_action.trigger_after_ticks)
                    .ok_or(LaunchMatrixError::TickOverflow {
                        context: "跟随动作计划时刻计算",
                    })?,
            )
        } else {
            None
        };

        if let Some(st) = self.track_states.get_mut(&track_id) {
            st.active_scene = Some(scene_index);
            st.active_start_tick = at_tick;
            st.active_playhead_offset_ticks = playhead_offset;
            st.next_follow_action_tick = next_follow_tick;
        }

        let launch_ev = MatrixScheduleEvent::ClipLaunched {
            track_id,
            scene_index,
            at_tick,
            playhead_offset_ticks: playhead_offset,
            legato_applied,
            reason_zh,
        };
        self.push_event(launch_ev.clone());
        emitted.push(launch_ev);
        Ok(())
    }

    fn find_blocking_muted_group(&self, track_id: u16) -> Option<(u16, String)> {
        for group in self.mute_groups.values() {
            if group.muted
                && group.mode == MuteGroupMode::LinkedMuteToggle
                && group.member_tracks.contains(&track_id)
            {
                return Some((group.group_id, group.name.clone()));
            }
        }
        None
    }

    fn collect_choke_targets(&self, source_track_id: u16) -> Vec<(u16, String, u16)> {
        let mut targets = Vec::new();
        for group in self.mute_groups.values() {
            if group.mode == MuteGroupMode::ExclusiveChoke
                && !group.muted
                && group.member_tracks.contains(&source_track_id)
            {
                for &member in &group.member_tracks {
                    if member != source_track_id {
                        targets.push((group.group_id, group.name.clone(), member));
                    }
                }
            }
        }
        targets
    }

    fn push_event(&mut self, event: MatrixScheduleEvent) {
        if self.event_log.len() >= MAX_EVENT_LOG_CAPACITY {
            self.event_log.remove(0);
        }
        self.event_log.push(event);
    }

    pub fn diagnostic_snapshot(&self) -> Result<MatrixDiagnosticSnapshot, LaunchMatrixError> {
        let pos = self.time_signature.position_at(self.current_tick)?;
        let active_clip_count = self
            .track_states
            .values()
            .filter(|st| st.active_scene.is_some())
            .count();
        let queued_command_count = self
            .track_states
            .values()
            .filter(|st| st.queued_command.is_some())
            .count();
        Ok(MatrixDiagnosticSnapshot {
            current_tick: self.current_tick,
            position_zh: pos.display_zh(),
            time_signature_zh: self.time_signature.display_zh(),
            global_quantization_zh: self.global_quantization.label_zh(),
            track_count: self.tracks.len(),
            scene_count: self.scenes.len(),
            clip_count: self.slots.len(),
            active_clip_count,
            queued_command_count,
            mute_group_count: self.mute_groups.len(),
            event_log_count: self.event_log.len(),
        })
    }
}

#[cfg(test)]
mod tests;
