use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};

const MIN_BPM_MILLIS: u32 = 20_000;
const MAX_BPM_MILLIS: u32 = 300_000;
const MAX_RAMP_BEATS: u32 = 256;
const MAX_NUMERATOR: u8 = 32;
const MAX_ACTIONS_PER_MACRO: usize = 64;
const MAX_PRIORITY: u16 = 1_000;
const MAX_TRANSITION_WINDOW_MS: u32 = 10_000;
const MAX_FOLLOW_DELAY_BEATS: u32 = 256;
const PERMILLE_MAX: u16 = 1_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SceneTempoSignatureMacroError {
    InvalidMacroId,
    EmptyMacroName,
    InvalidSceneId,
    InvalidTempoBpm { bpm_millis: u32 },
    InvalidTempoRampBeats { beats: u32 },
    InvalidTimeSignature { numerator: u8, denominator: u8 },
    EmptyActionList,
    TooManyActions { count: usize, limit: usize },
    DuplicateActionId { action_id: u32 },
    DuplicateTriggerBinding { trigger_key: String },
    ActionNotFound { action_id: u32 },
    MacroNotFound { macro_id: u32 },
    MacroDisabled { macro_id: u32 },
    InvalidPriority { priority: u16 },
    InvalidTransitionWindowMs { window_ms: u32 },
    InvalidFollowActionDelayBeats { beats: u32 },
    MissingSceneReference { scene_id: u32 },
    CycleDetectedInFollowChain { macro_id: u32 },
    InvalidTriggerChannel { channel: u8 },
    InvalidTriggerNote { note: u8 },
    InvalidTriggerControl { cc: u8, value: u8 },
    EmptyHotkeyCode,
    TransportNotRunning,
    ArithmeticOverflow,
}

impl Display for SceneTempoSignatureMacroError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMacroId => write!(f, "宏编号必须大于零"),
            Self::EmptyMacroName => write!(f, "宏名称不能为空"),
            Self::InvalidSceneId => write!(f, "场景编号必须大于零"),
            Self::InvalidTempoBpm { bpm_millis } => {
                write!(f, "速度值超出合法范围（千分之一拍每分钟）：{bpm_millis}")
            }
            Self::InvalidTempoRampBeats { beats } => {
                write!(f, "速度渐变拍数超出上限：{beats}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号不合法：{numerator}/{denominator}")
            }
            Self::EmptyActionList => write!(f, "宏动作列表不能为空"),
            Self::TooManyActions { count, limit } => {
                write!(f, "宏动作数量超出上限：{count} > {limit}")
            }
            Self::DuplicateActionId { action_id } => {
                write!(f, "宏内存在重复动作编号：{action_id}")
            }
            Self::DuplicateTriggerBinding { trigger_key } => {
                write!(f, "触发源已绑定到其他宏：{trigger_key}")
            }
            Self::ActionNotFound { action_id } => {
                write!(f, "未找到指定动作编号：{action_id}")
            }
            Self::MacroNotFound { macro_id } => {
                write!(f, "未找到指定宏编号：{macro_id}")
            }
            Self::MacroDisabled { macro_id } => {
                write!(f, "宏当前处于禁用状态：{macro_id}")
            }
            Self::InvalidPriority { priority } => {
                write!(f, "宏优先级超出合法范围（1 至 1000）：{priority}")
            }
            Self::InvalidTransitionWindowMs { window_ms } => {
                write!(f, "过渡窗口毫秒数超出上限：{window_ms}")
            }
            Self::InvalidFollowActionDelayBeats { beats } => {
                write!(f, "联动后续延迟拍数超出上限：{beats}")
            }
            Self::MissingSceneReference { scene_id } => {
                write!(f, "引用的场景未在注册表中登记：{scene_id}")
            }
            Self::CycleDetectedInFollowChain { macro_id } => {
                write!(f, "宏联动链路检测到循环引用：{macro_id}")
            }
            Self::InvalidTriggerChannel { channel } => {
                write!(f, "触发通道超出合法范围（1 至 16）：{channel}")
            }
            Self::InvalidTriggerNote { note } => {
                write!(f, "触发音符编号超出合法范围（0 至 127）：{note}")
            }
            Self::InvalidTriggerControl { cc, value } => {
                write!(
                    f,
                    "触发控制参数超出合法范围（0 至 127）：cc={cc}, value={value}"
                )
            }
            Self::EmptyHotkeyCode => write!(f, "快捷键标识不能为空"),
            Self::TransportNotRunning => write!(f, "当前走带未运行，无法触发该宏"),
            Self::ArithmeticOverflow => write!(f, "时间轴或速度计算发生溢出"),
        }
    }
}

impl Error for SceneTempoSignatureMacroError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SceneTempoSignatureMacroError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate()?;
        Ok(sig)
    }

    pub fn validate(&self) -> Result<(), SceneTempoSignatureMacroError> {
        let valid_den = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > MAX_NUMERATOR || !valid_den {
            return Err(SceneTempoSignatureMacroError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn bar_sixteenths(&self) -> Result<u16, SceneTempoSignatureMacroError> {
        self.validate()?;
        let numerator = u16::from(self.numerator);
        let factor = match self.denominator {
            1 => 16u16,
            2 => 8u16,
            4 => 4u16,
            8 => 2u16,
            16 => 1u16,
            32 => return Ok((numerator.saturating_add(1)) / 2),
            _ => {
                return Err(SceneTempoSignatureMacroError::InvalidTimeSignature {
                    numerator: self.numerator,
                    denominator: self.denominator,
                });
            }
        };
        numerator
            .checked_mul(factor)
            .ok_or(SceneTempoSignatureMacroError::ArithmeticOverflow)
    }

    pub fn beat_sixteenths(&self) -> Result<u16, SceneTempoSignatureMacroError> {
        self.validate()?;
        let unit = match self.denominator {
            1 => 16u16,
            2 => 8u16,
            4 => 4u16,
            8 => 2u16,
            16 => 1u16,
            32 => 1u16,
            _ => {
                return Err(SceneTempoSignatureMacroError::InvalidTimeSignature {
                    numerator: self.numerator,
                    denominator: self.denominator,
                });
            }
        };
        Ok(unit)
    }

    pub fn is_compound(&self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator % 3 == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoRampCurve {
    Step,
    Linear,
    EaseIn,
    EaseOut,
    SCurve,
}

impl TempoRampCurve {
    pub fn interpolate_bpm_millis(
        &self,
        start_bpm_millis: u32,
        target_bpm_millis: u32,
        progress_permille: u16,
    ) -> Result<u32, SceneTempoSignatureMacroError> {
        let clamped = progress_permille.min(PERMILLE_MAX);
        if clamped == 0 {
            return Ok(start_bpm_millis);
        }
        if clamped == PERMILLE_MAX {
            return Ok(target_bpm_millis);
        }
        let t = u64::from(clamped);
        let p = u64::from(PERMILLE_MAX);
        let curved = match self {
            Self::Step => 0u64,
            Self::Linear => t,
            Self::EaseIn => (t * t) / p,
            Self::EaseOut => {
                let inv = p - t;
                p - (inv * inv) / p
            }
            Self::SCurve => {
                if t < p / 2 {
                    (2 * t * t) / p
                } else {
                    let inv = p - t;
                    p - (2 * inv * inv) / p
                }
            }
        };

        let start = i64::from(start_bpm_millis);
        let target = i64::from(target_bpm_millis);
        let delta = target
            .checked_sub(start)
            .ok_or(SceneTempoSignatureMacroError::ArithmeticOverflow)?;
        let offset = delta
            .checked_mul(curved as i64)
            .ok_or(SceneTempoSignatureMacroError::ArithmeticOverflow)?
            / p as i64;
        let result = start
            .checked_add(offset)
            .ok_or(SceneTempoSignatureMacroError::ArithmeticOverflow)?;
        u32::try_from(result).map_err(|_| SceneTempoSignatureMacroError::ArithmeticOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoTarget {
    pub target_bpm_millis: u32,
    pub ramp_beats: u32,
    pub curve: TempoRampCurve,
}

impl TempoTarget {
    pub fn new(
        target_bpm_millis: u32,
        ramp_beats: u32,
        curve: TempoRampCurve,
    ) -> Result<Self, SceneTempoSignatureMacroError> {
        let target = Self {
            target_bpm_millis,
            ramp_beats,
            curve,
        };
        target.validate()?;
        Ok(target)
    }

    pub fn validate(&self) -> Result<(), SceneTempoSignatureMacroError> {
        if self.target_bpm_millis < MIN_BPM_MILLIS || self.target_bpm_millis > MAX_BPM_MILLIS {
            return Err(SceneTempoSignatureMacroError::InvalidTempoBpm {
                bpm_millis: self.target_bpm_millis,
            });
        }
        if self.ramp_beats > MAX_RAMP_BEATS {
            return Err(SceneTempoSignatureMacroError::InvalidTempoRampBeats {
                beats: self.ramp_beats,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchQuantize {
    Immediate,
    Sixteenth,
    Eighth,
    Beat,
    HalfBar,
    Bar,
    TwoBars,
    FourBars,
}

impl LaunchQuantize {
    pub fn grid_sixteenths(
        &self,
        signature: &TimeSignature,
    ) -> Result<u16, SceneTempoSignatureMacroError> {
        let bar = signature.bar_sixteenths()?;
        let beat = signature.beat_sixteenths()?;
        let grid = match self {
            Self::Immediate => 0,
            Self::Sixteenth => 1,
            Self::Eighth => 2,
            Self::Beat => beat,
            Self::HalfBar => (bar / 2).max(1),
            Self::Bar => bar,
            Self::TwoBars => bar
                .checked_mul(2)
                .ok_or(SceneTempoSignatureMacroError::ArithmeticOverflow)?,
            Self::FourBars => bar
                .checked_mul(4)
                .ok_or(SceneTempoSignatureMacroError::ArithmeticOverflow)?,
        };
        Ok(grid)
    }

    pub fn next_trigger_sixteenth(
        &self,
        current_sixteenth: u64,
        signature: &TimeSignature,
    ) -> Result<u64, SceneTempoSignatureMacroError> {
        let grid = u64::from(self.grid_sixteenths(signature)?);
        if grid == 0 {
            return Ok(current_sixteenth);
        }
        let remainder = current_sixteenth % grid;
        if remainder == 0 {
            Ok(current_sixteenth)
        } else {
            current_sixteenth
                .checked_add(grid - remainder)
                .ok_or(SceneTempoSignatureMacroError::ArithmeticOverflow)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneLaunchMode {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroActionKind {
    LaunchScene {
        scene_id: u32,
        launch_mode: SceneLaunchMode,
    },
    SetTempo {
        target: TempoTarget,
    },
    SetTimeSignature {
        signature: TimeSignature,
    },
    SetTempoAndSignature {
        target: TempoTarget,
        signature: TimeSignature,
    },
    ArmSceneFollow {
        scene_id: u32,
        delay_beats: u32,
    },
    ChainMacro {
        next_macro_id: u32,
        delay_beats: u32,
    },
    CancelPendingLaunches,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroAction {
    pub action_id: u32,
    pub kind: MacroActionKind,
    pub offset_beats: u32,
    pub enabled: bool,
}

impl MacroAction {
    pub fn validate(
        &self,
        known_scenes: &BTreeSet<u32>,
    ) -> Result<(), SceneTempoSignatureMacroError> {
        if self.offset_beats > MAX_FOLLOW_DELAY_BEATS {
            return Err(
                SceneTempoSignatureMacroError::InvalidFollowActionDelayBeats {
                    beats: self.offset_beats,
                },
            );
        }
        match &self.kind {
            MacroActionKind::LaunchScene { scene_id, .. } => {
                if *scene_id == 0 {
                    return Err(SceneTempoSignatureMacroError::InvalidSceneId);
                }
                if !known_scenes.contains(scene_id) {
                    return Err(SceneTempoSignatureMacroError::MissingSceneReference {
                        scene_id: *scene_id,
                    });
                }
            }
            MacroActionKind::SetTempo { target } => target.validate()?,
            MacroActionKind::SetTimeSignature { signature } => signature.validate()?,
            MacroActionKind::SetTempoAndSignature { target, signature } => {
                target.validate()?;
                signature.validate()?;
            }
            MacroActionKind::ArmSceneFollow {
                scene_id,
                delay_beats,
            } => {
                if *scene_id == 0 {
                    return Err(SceneTempoSignatureMacroError::InvalidSceneId);
                }
                if !known_scenes.contains(scene_id) {
                    return Err(SceneTempoSignatureMacroError::MissingSceneReference {
                        scene_id: *scene_id,
                    });
                }
                if *delay_beats > MAX_FOLLOW_DELAY_BEATS {
                    return Err(
                        SceneTempoSignatureMacroError::InvalidFollowActionDelayBeats {
                            beats: *delay_beats,
                        },
                    );
                }
            }
            MacroActionKind::ChainMacro {
                next_macro_id,
                delay_beats,
            } => {
                if *next_macro_id == 0 {
                    return Err(SceneTempoSignatureMacroError::InvalidMacroId);
                }
                if *delay_beats > MAX_FOLLOW_DELAY_BEATS {
                    return Err(
                        SceneTempoSignatureMacroError::InvalidFollowActionDelayBeats {
                            beats: *delay_beats,
                        },
                    );
                }
            }
            MacroActionKind::CancelPendingLaunches => {}
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TriggerSource {
    Pad { channel: u8, note: u8 },
    ControlChange { channel: u8, cc: u8, min_value: u8 },
    Hotkey { key_code: String },
    SceneFollow { source_scene_id: u32 },
}

impl TriggerSource {
    pub fn validate(
        &self,
        known_scenes: &BTreeSet<u32>,
    ) -> Result<(), SceneTempoSignatureMacroError> {
        match self {
            Self::Pad { channel, note } => {
                if *channel == 0 || *channel > 16 {
                    return Err(SceneTempoSignatureMacroError::InvalidTriggerChannel {
                        channel: *channel,
                    });
                }
                if *note > 127 {
                    return Err(SceneTempoSignatureMacroError::InvalidTriggerNote { note: *note });
                }
            }
            Self::ControlChange {
                channel,
                cc,
                min_value,
            } => {
                if *channel == 0 || *channel > 16 {
                    return Err(SceneTempoSignatureMacroError::InvalidTriggerChannel {
                        channel: *channel,
                    });
                }
                if *cc > 127 || *min_value > 127 {
                    return Err(SceneTempoSignatureMacroError::InvalidTriggerControl {
                        cc: *cc,
                        value: *min_value,
                    });
                }
            }
            Self::Hotkey { key_code } => {
                if key_code.trim().is_empty() {
                    return Err(SceneTempoSignatureMacroError::EmptyHotkeyCode);
                }
            }
            Self::SceneFollow { source_scene_id } => {
                if *source_scene_id == 0 {
                    return Err(SceneTempoSignatureMacroError::InvalidSceneId);
                }
                if !known_scenes.contains(source_scene_id) {
                    return Err(SceneTempoSignatureMacroError::MissingSceneReference {
                        scene_id: *source_scene_id,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn canonical_key(&self) -> String {
        match self {
            Self::Pad { channel, note } => format!("pad:{channel}:{note}"),
            Self::ControlChange {
                channel,
                cc,
                min_value,
            } => format!("cc:{channel}:{cc}:{min_value}"),
            Self::Hotkey { key_code } => format!("key:{}", key_code.trim().to_ascii_uppercase()),
            Self::SceneFollow { source_scene_id } => format!("follow:{source_scene_id}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchMacroSpec {
    pub macro_id: u32,
    pub name: String,
    pub priority: u16,
    pub quantize: LaunchQuantize,
    pub transition_window_ms: u32,
    pub enabled: bool,
    pub require_running_transport: bool,
    pub triggers: Vec<TriggerSource>,
    pub actions: Vec<MacroAction>,
}

impl LaunchMacroSpec {
    pub fn new(
        macro_id: u32,
        name: impl Into<String>,
        priority: u16,
        quantize: LaunchQuantize,
        transition_window_ms: u32,
    ) -> Result<Self, SceneTempoSignatureMacroError> {
        let name_str = name.into();
        if macro_id == 0 {
            return Err(SceneTempoSignatureMacroError::InvalidMacroId);
        }
        if name_str.trim().is_empty() {
            return Err(SceneTempoSignatureMacroError::EmptyMacroName);
        }
        if priority == 0 || priority > MAX_PRIORITY {
            return Err(SceneTempoSignatureMacroError::InvalidPriority { priority });
        }
        if transition_window_ms > MAX_TRANSITION_WINDOW_MS {
            return Err(SceneTempoSignatureMacroError::InvalidTransitionWindowMs {
                window_ms: transition_window_ms,
            });
        }
        Ok(Self {
            macro_id,
            name: name_str,
            priority,
            quantize,
            transition_window_ms,
            enabled: true,
            require_running_transport: false,
            triggers: Vec::new(),
            actions: Vec::new(),
        })
    }

    pub fn with_trigger(mut self, trigger: TriggerSource) -> Self {
        self.triggers.push(trigger);
        self
    }

    pub fn with_action(mut self, action: MacroAction) -> Self {
        self.actions.push(action);
        self
    }

    pub fn with_require_running_transport(mut self, required: bool) -> Self {
        self.require_running_transport = required;
        self
    }

    pub fn validate(
        &self,
        known_scenes: &BTreeSet<u32>,
    ) -> Result<(), SceneTempoSignatureMacroError> {
        if self.macro_id == 0 {
            return Err(SceneTempoSignatureMacroError::InvalidMacroId);
        }
        if self.name.trim().is_empty() {
            return Err(SceneTempoSignatureMacroError::EmptyMacroName);
        }
        if self.priority == 0 || self.priority > MAX_PRIORITY {
            return Err(SceneTempoSignatureMacroError::InvalidPriority {
                priority: self.priority,
            });
        }
        if self.transition_window_ms > MAX_TRANSITION_WINDOW_MS {
            return Err(SceneTempoSignatureMacroError::InvalidTransitionWindowMs {
                window_ms: self.transition_window_ms,
            });
        }
        if self.actions.is_empty() {
            return Err(SceneTempoSignatureMacroError::EmptyActionList);
        }
        if self.actions.len() > MAX_ACTIONS_PER_MACRO {
            return Err(SceneTempoSignatureMacroError::TooManyActions {
                count: self.actions.len(),
                limit: MAX_ACTIONS_PER_MACRO,
            });
        }

        let mut seen_triggers = BTreeSet::new();
        for trigger in &self.triggers {
            trigger.validate(known_scenes)?;
            let key = trigger.canonical_key();
            if !seen_triggers.insert(key.clone()) {
                return Err(SceneTempoSignatureMacroError::DuplicateTriggerBinding {
                    trigger_key: key,
                });
            }
        }

        let mut seen_actions = BTreeSet::new();
        for action in &self.actions {
            if !seen_actions.insert(action.action_id) {
                return Err(SceneTempoSignatureMacroError::DuplicateActionId {
                    action_id: action.action_id,
                });
            }
            action.validate(known_scenes)?;
        }

        Ok(())
    }

    pub fn effective_tempo_target(&self) -> Option<&TempoTarget> {
        let mut selected: Option<(u32, u32, &TempoTarget)> = None;
        for action in &self.actions {
            if !action.enabled {
                continue;
            }
            let target = match &action.kind {
                MacroActionKind::SetTempo { target }
                | MacroActionKind::SetTempoAndSignature { target, .. } => target,
                _ => continue,
            };
            match selected {
                None => selected = Some((action.offset_beats, action.action_id, target)),
                Some((best_off, best_id, _))
                    if (action.offset_beats, action.action_id) >= (best_off, best_id) =>
                {
                    selected = Some((action.offset_beats, action.action_id, target));
                }
                _ => {}
            }
        }
        selected.map(|(_, _, t)| t)
    }

    pub fn effective_signature(&self) -> Option<&TimeSignature> {
        let mut selected: Option<(u32, u32, &TimeSignature)> = None;
        for action in &self.actions {
            if !action.enabled {
                continue;
            }
            let signature = match &action.kind {
                MacroActionKind::SetTimeSignature { signature }
                | MacroActionKind::SetTempoAndSignature { signature, .. } => signature,
                _ => continue,
            };
            match selected {
                None => selected = Some((action.offset_beats, action.action_id, signature)),
                Some((best_off, best_id, _))
                    if (action.offset_beats, action.action_id) >= (best_off, best_id) =>
                {
                    selected = Some((action.offset_beats, action.action_id, signature));
                }
                _ => {}
            }
        }
        selected.map(|(_, _, s)| s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledMacroEvent {
    pub action_id: u32,
    pub execute_sixteenth: u64,
    pub kind: MacroActionKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroExecutionPlan {
    pub macro_id: u32,
    pub macro_name: String,
    pub trigger_sixteenth: u64,
    pub resulting_bpm_millis: u32,
    pub resulting_signature: TimeSignature,
    pub transition_window_ms: u32,
    pub events: Vec<ScheduledMacroEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacroEngineSnapshot {
    pub total_macros: usize,
    pub enabled_macros: usize,
    pub total_triggers: usize,
    pub total_actions: usize,
    pub registered_scenes: usize,
    pub has_follow_cycles: bool,
}

#[derive(Debug, Clone, Default)]
pub struct MacroRegistry {
    macros: BTreeMap<u32, LaunchMacroSpec>,
    trigger_index: BTreeMap<String, u32>,
    known_scenes: BTreeSet<u32>,
}

impl MacroRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_scene(&mut self, scene_id: u32) -> Result<(), SceneTempoSignatureMacroError> {
        if scene_id == 0 {
            return Err(SceneTempoSignatureMacroError::InvalidSceneId);
        }
        self.known_scenes.insert(scene_id);
        Ok(())
    }

    pub fn register_macro(
        &mut self,
        spec: LaunchMacroSpec,
    ) -> Result<(), SceneTempoSignatureMacroError> {
        spec.validate(&self.known_scenes)?;
        for trigger in &spec.triggers {
            let key = trigger.canonical_key();
            if let Some(existing_id) = self.trigger_index.get(&key) {
                if *existing_id != spec.macro_id {
                    return Err(SceneTempoSignatureMacroError::DuplicateTriggerBinding {
                        trigger_key: key,
                    });
                }
            }
        }

        if let Some(old_spec) = self.macros.remove(&spec.macro_id) {
            for old_trigger in &old_spec.triggers {
                self.trigger_index.remove(&old_trigger.canonical_key());
            }
        }

        for trigger in &spec.triggers {
            self.trigger_index
                .insert(trigger.canonical_key(), spec.macro_id);
        }
        self.macros.insert(spec.macro_id, spec);
        Ok(())
    }

    pub fn unregister_macro(
        &mut self,
        macro_id: u32,
    ) -> Result<LaunchMacroSpec, SceneTempoSignatureMacroError> {
        let removed = self
            .macros
            .remove(&macro_id)
            .ok_or(SceneTempoSignatureMacroError::MacroNotFound { macro_id })?;
        for trigger in &removed.triggers {
            self.trigger_index.remove(&trigger.canonical_key());
        }
        Ok(removed)
    }

    pub fn get_macro(&self, macro_id: u32) -> Option<&LaunchMacroSpec> {
        self.macros.get(&macro_id)
    }

    pub fn set_macro_enabled(
        &mut self,
        macro_id: u32,
        enabled: bool,
    ) -> Result<(), SceneTempoSignatureMacroError> {
        let spec = self
            .macros
            .get_mut(&macro_id)
            .ok_or(SceneTempoSignatureMacroError::MacroNotFound { macro_id })?;
        spec.enabled = enabled;
        Ok(())
    }

    pub fn set_action_enabled(
        &mut self,
        macro_id: u32,
        action_id: u32,
        enabled: bool,
    ) -> Result<(), SceneTempoSignatureMacroError> {
        let spec = self
            .macros
            .get_mut(&macro_id)
            .ok_or(SceneTempoSignatureMacroError::MacroNotFound { macro_id })?;
        let action = spec
            .actions
            .iter_mut()
            .find(|a| a.action_id == action_id)
            .ok_or(SceneTempoSignatureMacroError::ActionNotFound { action_id })?;
        action.enabled = enabled;
        Ok(())
    }

    pub fn resolve_trigger(&self, trigger: &TriggerSource) -> Option<&LaunchMacroSpec> {
        let key = trigger.canonical_key();
        let macro_id = self.trigger_index.get(&key)?;
        self.macros.get(macro_id)
    }

    pub fn detect_follow_cycles(&self) -> Result<(), SceneTempoSignatureMacroError> {
        let mut state: BTreeMap<u32, u8> = BTreeMap::new();
        for &macro_id in self.macros.keys() {
            if state.get(&macro_id).copied().unwrap_or(0) == 0 {
                self.dfs_cycle(macro_id, &mut state)?;
            }
        }
        Ok(())
    }

    fn dfs_cycle(
        &self,
        macro_id: u32,
        state: &mut BTreeMap<u32, u8>,
    ) -> Result<(), SceneTempoSignatureMacroError> {
        state.insert(macro_id, 1);
        if let Some(spec) = self.macros.get(&macro_id) {
            for action in &spec.actions {
                if !action.enabled {
                    continue;
                }
                if let MacroActionKind::ChainMacro { next_macro_id, .. } = action.kind {
                    let next_state = state.get(&next_macro_id).copied().unwrap_or(0);
                    if next_state == 1 {
                        return Err(SceneTempoSignatureMacroError::CycleDetectedInFollowChain {
                            macro_id: next_macro_id,
                        });
                    }
                    if next_state == 0 && self.macros.contains_key(&next_macro_id) {
                        self.dfs_cycle(next_macro_id, state)?;
                    }
                }
            }
        }
        state.insert(macro_id, 2);
        Ok(())
    }

    pub fn validate_all(&self) -> Result<(), SceneTempoSignatureMacroError> {
        for spec in self.macros.values() {
            spec.validate(&self.known_scenes)?;
            for action in &spec.actions {
                if let MacroActionKind::ChainMacro { next_macro_id, .. } = action.kind {
                    if !self.macros.contains_key(&next_macro_id) {
                        return Err(SceneTempoSignatureMacroError::MacroNotFound {
                            macro_id: next_macro_id,
                        });
                    }
                }
            }
        }
        self.detect_follow_cycles()
    }

    pub fn plan_trigger_execution(
        &self,
        macro_id: u32,
        current_sixteenth: u64,
        current_bpm_millis: u32,
        current_signature: TimeSignature,
        transport_running: bool,
    ) -> Result<MacroExecutionPlan, SceneTempoSignatureMacroError> {
        current_signature.validate()?;
        if current_bpm_millis < MIN_BPM_MILLIS || current_bpm_millis > MAX_BPM_MILLIS {
            return Err(SceneTempoSignatureMacroError::InvalidTempoBpm {
                bpm_millis: current_bpm_millis,
            });
        }
        let spec = self
            .macros
            .get(&macro_id)
            .ok_or(SceneTempoSignatureMacroError::MacroNotFound { macro_id })?;
        if !spec.enabled {
            return Err(SceneTempoSignatureMacroError::MacroDisabled { macro_id });
        }
        if spec.require_running_transport && !transport_running {
            return Err(SceneTempoSignatureMacroError::TransportNotRunning);
        }

        let trigger_sixteenth = spec
            .quantize
            .next_trigger_sixteenth(current_sixteenth, &current_signature)?;
        let beat_sixteenths = u64::from(current_signature.beat_sixteenths()?);

        let mut ordered_actions: Vec<&MacroAction> =
            spec.actions.iter().filter(|a| a.enabled).collect();
        ordered_actions.sort_by_key(|a| (a.offset_beats, a.action_id));

        let mut resulting_bpm_millis = current_bpm_millis;
        let mut resulting_signature = current_signature;
        let mut events = Vec::with_capacity(ordered_actions.len());

        for action in ordered_actions {
            let offset_sixteenths = u64::from(action.offset_beats)
                .checked_mul(beat_sixteenths)
                .ok_or(SceneTempoSignatureMacroError::ArithmeticOverflow)?;
            let execute_sixteenth = trigger_sixteenth
                .checked_add(offset_sixteenths)
                .ok_or(SceneTempoSignatureMacroError::ArithmeticOverflow)?;

            match &action.kind {
                MacroActionKind::SetTempo { target } => {
                    resulting_bpm_millis = target.target_bpm_millis;
                }
                MacroActionKind::SetTimeSignature { signature } => {
                    resulting_signature = *signature;
                }
                MacroActionKind::SetTempoAndSignature { target, signature } => {
                    resulting_bpm_millis = target.target_bpm_millis;
                    resulting_signature = *signature;
                }
                _ => {}
            }

            events.push(ScheduledMacroEvent {
                action_id: action.action_id,
                execute_sixteenth,
                kind: action.kind.clone(),
            });
        }

        Ok(MacroExecutionPlan {
            macro_id: spec.macro_id,
            macro_name: spec.name.clone(),
            trigger_sixteenth,
            resulting_bpm_millis,
            resulting_signature,
            transition_window_ms: spec.transition_window_ms,
            events,
        })
    }

    pub fn snapshot(&self) -> MacroEngineSnapshot {
        let enabled_macros = self.macros.values().filter(|m| m.enabled).count();
        let total_actions = self.macros.values().map(|m| m.actions.len()).sum();
        MacroEngineSnapshot {
            total_macros: self.macros.len(),
            enabled_macros,
            total_triggers: self.trigger_index.len(),
            total_actions,
            registered_scenes: self.known_scenes.len(),
            has_follow_cycles: self.detect_follow_cycles().is_err(),
        }
    }
}

#[cfg(test)]
mod tests;
