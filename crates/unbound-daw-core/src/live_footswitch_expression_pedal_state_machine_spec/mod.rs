use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_FOOTSWITCHES: usize = 64;
const MAX_EXPRESSION_PEDALS: usize = 16;
const MAX_RADIO_GROUPS: usize = 16;
const MAX_CHORDS: usize = 32;
const MAX_BINDINGS: usize = 128;
const MAX_AUDIT_EVENTS: usize = 512;
const MAX_TAP_TEMPO_SAMPLES: usize = 8;
const MAX_LUT_POINTS: usize = 33;
const MIDI_14BIT_MAX: u16 = 16383;
const MAX_DEBOUNCE_MS: u64 = 500;
const MAX_HOLD_THRESHOLD_MS: u64 = 10_000;
const MAX_DOUBLE_TAP_WINDOW_MS: u64 = 2_000;
const MAX_CHORD_WINDOW_MS: u64 = 500;
const MAX_STUCK_TIMEOUT_MS: u64 = 120_000;
const MAX_DISCONNECT_TIMEOUT_MS: u64 = 60_000;

pub fn spec_version() -> u32 {
    1
}

pub fn midi_14bit_max() -> u16 {
    MIDI_14BIT_MAX
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FootswitchSpecError {
    EmptyIdentifier { field: String },
    DuplicateIdentifier { kind: String, id: String },
    LimitExceeded { kind: String, limit: usize },
    UnknownReference { kind: String, id: String },
    InvalidTiming { id: String, detail: String },
    InvalidCalibration { id: String, detail: String },
    InvalidCurve { id: String, detail: String },
    InvalidBinding { id: String, detail: String },
    InvalidChord { id: String, detail: String },
    InvalidRadioGroup { id: String, detail: String },
    InvalidRawValue { id: String, value: u16, max: u16 },
    NonMonotonicTime { previous_ms: u64, current_ms: u64 },
}

impl fmt::Display for FootswitchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => {
                write!(f, "字段 {field} 标识不能为空")
            }
            Self::DuplicateIdentifier { kind, id } => {
                write!(f, "{kind} 标识重复：{id}")
            }
            Self::LimitExceeded { kind, limit } => {
                write!(f, "{kind} 数量超出上限 {limit}")
            }
            Self::UnknownReference { kind, id } => {
                write!(f, "引用了不存在的 {kind}：{id}")
            }
            Self::InvalidTiming { id, detail } => {
                write!(f, "时序配置无效（{id}）：{detail}")
            }
            Self::InvalidCalibration { id, detail } => {
                write!(f, "校准配置无效（{id}）：{detail}")
            }
            Self::InvalidCurve { id, detail } => {
                write!(f, "响应曲线配置无效（{id}）：{detail}")
            }
            Self::InvalidBinding { id, detail } => {
                write!(f, "绑定路由配置无效（{id}）：{detail}")
            }
            Self::InvalidChord { id, detail } => {
                write!(f, "组合踏板配置无效（{id}）：{detail}")
            }
            Self::InvalidRadioGroup { id, detail } => {
                write!(f, "互斥踏板组配置无效（{id}）：{detail}")
            }
            Self::InvalidRawValue { id, value, max } => {
                write!(f, "踏板 {id} 原始采样值 {value} 超出范围 0..={max}")
            }
            Self::NonMonotonicTime {
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "时间戳必须单调非递减：上次 {previous_ms}ms，当前 {current_ms}ms"
                )
            }
        }
    }
}

impl std::error::Error for FootswitchSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ContactPolarity {
    NormallyOpen,
    NormallyClosed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SwitchMode {
    Momentary,
    Latching,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TriggerTiming {
    OnPress,
    OnRelease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FootswitchGesture {
    Press,
    Release,
    Tap,
    DoubleTap,
    HoldStart,
    HoldRepeat,
    HoldRelease,
    LatchOn,
    LatchOff,
    ChordTriggered,
    ToeSwitchOn,
    ToeSwitchOff,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FootswitchConfig {
    pub id: String,
    pub label: String,
    pub polarity: ContactPolarity,
    pub mode: SwitchMode,
    pub trigger_timing: TriggerTiming,
    pub debounce_ms: u64,
    pub hold_threshold_ms: u64,
    pub hold_repeat_ms: Option<u64>,
    pub double_tap_window_ms: u64,
    pub radio_group_id: Option<String>,
    pub stuck_timeout_ms: u64,
    pub disconnect_timeout_ms: u64,
}

impl FootswitchConfig {
    pub fn momentary_default(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            polarity: ContactPolarity::NormallyOpen,
            mode: SwitchMode::Momentary,
            trigger_timing: TriggerTiming::OnRelease,
            debounce_ms: 20,
            hold_threshold_ms: 500,
            hold_repeat_ms: Some(150),
            double_tap_window_ms: 300,
            radio_group_id: None,
            stuck_timeout_ms: 15_000,
            disconnect_timeout_ms: 5_000,
        }
    }

    pub fn validate(&self) -> Result<(), FootswitchSpecError> {
        ensure_non_empty(&self.id, "footswitch.id")?;
        ensure_non_empty(&self.label, "footswitch.label")?;
        if self.debounce_ms > MAX_DEBOUNCE_MS {
            return Err(FootswitchSpecError::InvalidTiming {
                id: self.id.clone(),
                detail: format!(
                    "去抖窗口 {}ms 超过上限 {}ms",
                    self.debounce_ms, MAX_DEBOUNCE_MS
                ),
            });
        }
        if self.hold_threshold_ms == 0 || self.hold_threshold_ms > MAX_HOLD_THRESHOLD_MS {
            return Err(FootswitchSpecError::InvalidTiming {
                id: self.id.clone(),
                detail: format!(
                    "长按阈值 {}ms 必须处于 1..={}ms 区间",
                    self.hold_threshold_ms, MAX_HOLD_THRESHOLD_MS
                ),
            });
        }
        if let Some(repeat_ms) = self.hold_repeat_ms {
            if repeat_ms == 0 || repeat_ms > self.hold_threshold_ms {
                return Err(FootswitchSpecError::InvalidTiming {
                    id: self.id.clone(),
                    detail: format!(
                        "长按重复间隔 {repeat_ms}ms 必须处于 1..={}ms 区间",
                        self.hold_threshold_ms
                    ),
                });
            }
        }
        if self.double_tap_window_ms > MAX_DOUBLE_TAP_WINDOW_MS {
            return Err(FootswitchSpecError::InvalidTiming {
                id: self.id.clone(),
                detail: format!(
                    "双击窗口 {}ms 超过上限 {}ms",
                    self.double_tap_window_ms, MAX_DOUBLE_TAP_WINDOW_MS
                ),
            });
        }
        if self.stuck_timeout_ms == 0 || self.stuck_timeout_ms > MAX_STUCK_TIMEOUT_MS {
            return Err(FootswitchSpecError::InvalidTiming {
                id: self.id.clone(),
                detail: format!(
                    "卡死检测阈值 {}ms 必须处于 1..={}ms 区间",
                    self.stuck_timeout_ms, MAX_STUCK_TIMEOUT_MS
                ),
            });
        }
        if self.disconnect_timeout_ms == 0 || self.disconnect_timeout_ms > MAX_DISCONNECT_TIMEOUT_MS
        {
            return Err(FootswitchSpecError::InvalidTiming {
                id: self.id.clone(),
                detail: format!(
                    "断线检测阈值 {}ms 必须处于 1..={}ms 区间",
                    self.disconnect_timeout_ms, MAX_DISCONNECT_TIMEOUT_MS
                ),
            });
        }
        if let Some(group_id) = &self.radio_group_id {
            ensure_non_empty(group_id, "footswitch.radio_group_id")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioGroupSpec {
    pub id: String,
    pub member_ids: Vec<String>,
    pub allow_none_active: bool,
    pub default_active_id: Option<String>,
}

impl RadioGroupSpec {
    pub fn validate(&self) -> Result<(), FootswitchSpecError> {
        ensure_non_empty(&self.id, "radio_group.id")?;
        if self.member_ids.len() < 2 {
            return Err(FootswitchSpecError::InvalidRadioGroup {
                id: self.id.clone(),
                detail: "互斥踏板组至少需要 2 个成员".to_string(),
            });
        }
        let mut seen = BTreeSet::new();
        for member in &self.member_ids {
            ensure_non_empty(member, "radio_group.member_id")?;
            if !seen.insert(member.as_str()) {
                return Err(FootswitchSpecError::InvalidRadioGroup {
                    id: self.id.clone(),
                    detail: format!("成员踏板重复：{member}"),
                });
            }
        }
        if let Some(default_id) = &self.default_active_id {
            if !seen.contains(default_id.as_str()) {
                return Err(FootswitchSpecError::InvalidRadioGroup {
                    id: self.id.clone(),
                    detail: format!("默认激活踏板 {default_id} 不属于该互斥组"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordSpec {
    pub id: String,
    pub member_ids: Vec<String>,
    pub window_ms: u64,
}

impl ChordSpec {
    pub fn validate(&self) -> Result<(), FootswitchSpecError> {
        ensure_non_empty(&self.id, "chord.id")?;
        if self.member_ids.len() < 2 {
            return Err(FootswitchSpecError::InvalidChord {
                id: self.id.clone(),
                detail: "组合踏板至少需要 2 个成员".to_string(),
            });
        }
        if self.window_ms == 0 || self.window_ms > MAX_CHORD_WINDOW_MS {
            return Err(FootswitchSpecError::InvalidChord {
                id: self.id.clone(),
                detail: format!(
                    "同时按下判定窗口 {}ms 必须处于 1..={}ms 区间",
                    self.window_ms, MAX_CHORD_WINDOW_MS
                ),
            });
        }
        let mut seen = BTreeSet::new();
        for member in &self.member_ids {
            ensure_non_empty(member, "chord.member_id")?;
            if !seen.insert(member.as_str()) {
                return Err(FootswitchSpecError::InvalidChord {
                    id: self.id.clone(),
                    detail: format!("组合踏板成员重复：{member}"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ResponseCurve {
    Linear,
    Logarithmic { strength: f64 },
    Exponential { exponent: f64 },
    SCurve { steepness: f64 },
    LookupTable { points: Vec<(f64, f64)> },
}

impl ResponseCurve {
    pub fn validate(&self, id: &str) -> Result<(), FootswitchSpecError> {
        match self {
            Self::Linear => Ok(()),
            Self::Logarithmic { strength } => {
                if !strength.is_finite() || *strength <= 0.0 || *strength > 100.0 {
                    return Err(FootswitchSpecError::InvalidCurve {
                        id: id.to_string(),
                        detail: format!("对数曲线强度 {strength} 必须为 (0, 100] 内的有限数值"),
                    });
                }
                Ok(())
            }
            Self::Exponential { exponent } => {
                if !exponent.is_finite() || *exponent <= 0.1 || *exponent > 10.0 {
                    return Err(FootswitchSpecError::InvalidCurve {
                        id: id.to_string(),
                        detail: format!("指数曲线幂次 {exponent} 必须为 (0.1, 10.0] 内的有限数值"),
                    });
                }
                Ok(())
            }
            Self::SCurve { steepness } => {
                if !steepness.is_finite() || *steepness <= 0.0 || *steepness > 20.0 {
                    return Err(FootswitchSpecError::InvalidCurve {
                        id: id.to_string(),
                        detail: format!("S 曲线陡度 {steepness} 必须为 (0, 20] 内的有限数值"),
                    });
                }
                Ok(())
            }
            Self::LookupTable { points } => {
                if points.len() < 2 || points.len() > MAX_LUT_POINTS {
                    return Err(FootswitchSpecError::InvalidCurve {
                        id: id.to_string(),
                        detail: format!(
                            "分段查表点数 {} 必须处于 2..={MAX_LUT_POINTS} 区间",
                            points.len()
                        ),
                    });
                }
                let mut prev_x = -1.0_f64;
                for (index, &(x, y)) in points.iter().enumerate() {
                    if !x.is_finite()
                        || !y.is_finite()
                        || !(0.0..=1.0).contains(&x)
                        || !(0.0..=1.0).contains(&y)
                    {
                        return Err(FootswitchSpecError::InvalidCurve {
                            id: id.to_string(),
                            detail: format!(
                                "查表节点 #{index} 坐标 ({x}, {y}) 必须为 [0, 1] 内的有限数值"
                            ),
                        });
                    }
                    if index > 0 && x <= prev_x {
                        return Err(FootswitchSpecError::InvalidCurve {
                            id: id.to_string(),
                            detail: format!(
                                "查表节点 X 坐标必须严格递增：节点 #{index} 为 {x}，前项为 {prev_x}"
                            ),
                        });
                    }
                    prev_x = x;
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(&self, input: f64) -> f64 {
        let x = input.clamp(0.0, 1.0);
        let y = match self {
            Self::Linear => x,
            Self::Logarithmic { strength } => {
                let s = strength.max(1e-6);
                (1.0 + s * x).ln() / (1.0 + s).ln()
            }
            Self::Exponential { exponent } => x.powf(*exponent),
            Self::SCurve { steepness } => {
                let k = steepness.max(1e-6);
                let raw = 1.0 / (1.0 + (-k * (x - 0.5)).exp());
                let low = 1.0 / (1.0 + (k * 0.5).exp());
                let high = 1.0 / (1.0 + (-k * 0.5).exp());
                (raw - low) / (high - low)
            }
            Self::LookupTable { points } => evaluate_lut(points, x),
        };
        y.clamp(0.0, 1.0)
    }
}

fn evaluate_lut(points: &[(f64, f64)], x: f64) -> f64 {
    let Some(&(first_x, first_y)) = points.first() else {
        return x;
    };
    if x <= first_x {
        return first_y;
    }
    let Some(&(last_x, last_y)) = points.last() else {
        return x;
    };
    if x >= last_x {
        return last_y;
    }
    for pair in points.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        if x >= x0 && x <= x1 {
            let span = (x1 - x0).max(1e-12);
            let t = (x - x0) / span;
            return y0 + (y1 - y0) * t;
        }
    }
    last_y
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToeSwitchConfig {
    pub enabled: bool,
    pub engage_threshold: f64,
    pub release_threshold: f64,
}

impl ToeSwitchConfig {
    pub fn disabled() -> Self {
        Self {
            enabled: false,
            engage_threshold: 0.96,
            release_threshold: 0.88,
        }
    }

    pub fn validate(&self, id: &str) -> Result<(), FootswitchSpecError> {
        if !self.engage_threshold.is_finite()
            || !self.release_threshold.is_finite()
            || !(0.0..=1.0).contains(&self.engage_threshold)
            || !(0.0..=1.0).contains(&self.release_threshold)
        {
            return Err(FootswitchSpecError::InvalidCalibration {
                id: id.to_string(),
                detail: "踏板虚拟开关阈值必须处于 [0, 1] 区间".to_string(),
            });
        }
        if self.enabled && self.release_threshold >= self.engage_threshold {
            return Err(FootswitchSpecError::InvalidCalibration {
                id: id.to_string(),
                detail: format!(
                    "虚拟开关释放阈值 {} 必须小于触发阈值 {}",
                    self.release_threshold, self.engage_threshold
                ),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpressionPedalConfig {
    pub id: String,
    pub label: String,
    pub raw_max: u16,
    pub heel_min: u16,
    pub toe_max: u16,
    pub heel_deadzone: f64,
    pub toe_deadzone: f64,
    pub invert_polarity: bool,
    pub hysteresis: f64,
    pub max_slew_per_sec: f64,
    pub curve: ResponseCurve,
    pub toe_switch: ToeSwitchConfig,
    pub disconnect_timeout_ms: u64,
}

impl ExpressionPedalConfig {
    pub fn midi_14bit_default(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            raw_max: MIDI_14BIT_MAX,
            heel_min: 0,
            toe_max: MIDI_14BIT_MAX,
            heel_deadzone: 0.02,
            toe_deadzone: 0.02,
            invert_polarity: false,
            hysteresis: 0.005,
            max_slew_per_sec: 12.0,
            curve: ResponseCurve::Linear,
            toe_switch: ToeSwitchConfig {
                enabled: true,
                engage_threshold: 0.96,
                release_threshold: 0.88,
            },
            disconnect_timeout_ms: 5_000,
        }
    }

    pub fn validate(&self) -> Result<(), FootswitchSpecError> {
        ensure_non_empty(&self.id, "expression_pedal.id")?;
        ensure_non_empty(&self.label, "expression_pedal.label")?;
        if self.raw_max == 0 || self.raw_max > MIDI_14BIT_MAX {
            return Err(FootswitchSpecError::InvalidCalibration {
                id: self.id.clone(),
                detail: format!(
                    "原始最大值 {} 必须处于 1..={MIDI_14BIT_MAX} 区间",
                    self.raw_max
                ),
            });
        }
        if self.heel_min >= self.toe_max || self.toe_max > self.raw_max {
            return Err(FootswitchSpecError::InvalidCalibration {
                id: self.id.clone(),
                detail: format!(
                    "端点校准无效：Heel={} 必须小于 Toe={} 且不超过 {}",
                    self.heel_min, self.toe_max, self.raw_max
                ),
            });
        }
        if !self.heel_deadzone.is_finite()
            || !self.toe_deadzone.is_finite()
            || self.heel_deadzone < 0.0
            || self.toe_deadzone < 0.0
            || self.heel_deadzone + self.toe_deadzone >= 0.9
        {
            return Err(FootswitchSpecError::InvalidCalibration {
                id: self.id.clone(),
                detail: format!(
                    "死区配置无效：Heel={} Toe={}，总和必须小于 0.9",
                    self.heel_deadzone, self.toe_deadzone
                ),
            });
        }
        if !self.hysteresis.is_finite() || !(0.0..=0.25).contains(&self.hysteresis) {
            return Err(FootswitchSpecError::InvalidCalibration {
                id: self.id.clone(),
                detail: format!("迟滞防抖阈值 {} 必须处于 [0, 0.25] 区间", self.hysteresis),
            });
        }
        if !self.max_slew_per_sec.is_finite()
            || self.max_slew_per_sec <= 0.0
            || self.max_slew_per_sec > 1000.0
        {
            return Err(FootswitchSpecError::InvalidCalibration {
                id: self.id.clone(),
                detail: format!(
                    "平滑速率限制 {} 必须处于 (0, 1000] 区间",
                    self.max_slew_per_sec
                ),
            });
        }
        if self.disconnect_timeout_ms == 0 || self.disconnect_timeout_ms > MAX_DISCONNECT_TIMEOUT_MS
        {
            return Err(FootswitchSpecError::InvalidTiming {
                id: self.id.clone(),
                detail: format!(
                    "断线检测阈值 {}ms 必须处于 1..={MAX_DISCONNECT_TIMEOUT_MS}ms 区间",
                    self.disconnect_timeout_ms
                ),
            });
        }
        self.curve.validate(&self.id)?;
        self.toe_switch.validate(&self.id)?;
        Ok(())
    }

    pub fn calibrate_normalized(&self, raw_value: u16) -> Result<f64, FootswitchSpecError> {
        if raw_value > self.raw_max {
            return Err(FootswitchSpecError::InvalidRawValue {
                id: self.id.clone(),
                value: raw_value,
                max: self.raw_max,
            });
        }
        let span = f64::from(self.toe_max - self.heel_min);
        let clamped = raw_value.clamp(self.heel_min, self.toe_max);
        let mut norm = f64::from(clamped - self.heel_min) / span;
        if self.invert_polarity {
            norm = 1.0 - norm;
        }
        let inner = 1.0 - self.heel_deadzone - self.toe_deadzone;
        let deadzoned = if norm <= self.heel_deadzone {
            0.0
        } else if norm >= 1.0 - self.toe_deadzone {
            1.0
        } else {
            (norm - self.heel_deadzone) / inner
        };
        Ok(self.curve.evaluate(deadzoned))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum BindingSource {
    Footswitch {
        id: String,
        gesture: FootswitchGesture,
    },
    Chord {
        id: String,
    },
    ExpressionPedal {
        id: String,
    },
    ToeSwitch {
        pedal_id: String,
        engaged: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum BindingTarget {
    SceneTrigger {
        scene_id: String,
    },
    TapTempoSample,
    LooperRecordOverdub {
        looper_id: String,
    },
    BypassToggle {
        target_id: String,
    },
    MacroParameter {
        macro_id: String,
        min_value: f64,
        max_value: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct BindingRoute {
    pub id: String,
    pub source: BindingSource,
    pub target: BindingTarget,
    pub bypass_stage_lock: bool,
}

impl BindingRoute {
    pub fn validate(&self) -> Result<(), FootswitchSpecError> {
        ensure_non_empty(&self.id, "binding.id")?;
        match &self.source {
            BindingSource::Footswitch { id, .. } => ensure_non_empty(id, "binding.source.id")?,
            BindingSource::Chord { id } => ensure_non_empty(id, "binding.source.id")?,
            BindingSource::ExpressionPedal { id } => ensure_non_empty(id, "binding.source.id")?,
            BindingSource::ToeSwitch { pedal_id, .. } => {
                ensure_non_empty(pedal_id, "binding.source.pedal_id")?
            }
        }
        match &self.target {
            BindingTarget::SceneTrigger { scene_id } => {
                ensure_non_empty(scene_id, "binding.target.scene_id")?;
            }
            BindingTarget::TapTempoSample => {}
            BindingTarget::LooperRecordOverdub { looper_id } => {
                ensure_non_empty(looper_id, "binding.target.looper_id")?;
            }
            BindingTarget::BypassToggle { target_id } => {
                ensure_non_empty(target_id, "binding.target.target_id")?;
            }
            BindingTarget::MacroParameter {
                macro_id,
                min_value,
                max_value,
            } => {
                ensure_non_empty(macro_id, "binding.target.macro_id")?;
                if !min_value.is_finite() || !max_value.is_finite() || min_value > max_value {
                    return Err(FootswitchSpecError::InvalidBinding {
                        id: self.id.clone(),
                        detail: format!("宏参数包络范围无效：min={min_value}，max={max_value}"),
                    });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FootswitchSystemSpec {
    pub footswitches: Vec<FootswitchConfig>,
    pub expression_pedals: Vec<ExpressionPedalConfig>,
    pub radio_groups: Vec<RadioGroupSpec>,
    pub chords: Vec<ChordSpec>,
    pub bindings: Vec<BindingRoute>,
    pub max_audit_events: usize,
}

impl FootswitchSystemSpec {
    pub fn validate(&self) -> Result<(), FootswitchSpecError> {
        if self.footswitches.len() > MAX_FOOTSWITCHES {
            return Err(FootswitchSpecError::LimitExceeded {
                kind: "脚踏开关".to_string(),
                limit: MAX_FOOTSWITCHES,
            });
        }
        if self.expression_pedals.len() > MAX_EXPRESSION_PEDALS {
            return Err(FootswitchSpecError::LimitExceeded {
                kind: "表情踏板".to_string(),
                limit: MAX_EXPRESSION_PEDALS,
            });
        }
        if self.radio_groups.len() > MAX_RADIO_GROUPS {
            return Err(FootswitchSpecError::LimitExceeded {
                kind: "互斥踏板组".to_string(),
                limit: MAX_RADIO_GROUPS,
            });
        }
        if self.chords.len() > MAX_CHORDS {
            return Err(FootswitchSpecError::LimitExceeded {
                kind: "组合踏板".to_string(),
                limit: MAX_CHORDS,
            });
        }
        if self.bindings.len() > MAX_BINDINGS {
            return Err(FootswitchSpecError::LimitExceeded {
                kind: "绑定路由".to_string(),
                limit: MAX_BINDINGS,
            });
        }
        if self.max_audit_events == 0 || self.max_audit_events > MAX_AUDIT_EVENTS {
            return Err(FootswitchSpecError::LimitExceeded {
                kind: "审计日志容量".to_string(),
                limit: MAX_AUDIT_EVENTS,
            });
        }

        let mut switch_ids = BTreeSet::new();
        for sw in &self.footswitches {
            sw.validate()?;
            if !switch_ids.insert(sw.id.as_str()) {
                return Err(FootswitchSpecError::DuplicateIdentifier {
                    kind: "脚踏开关".to_string(),
                    id: sw.id.clone(),
                });
            }
        }

        let mut pedal_ids = BTreeSet::new();
        for pedal in &self.expression_pedals {
            pedal.validate()?;
            if !pedal_ids.insert(pedal.id.as_str()) {
                return Err(FootswitchSpecError::DuplicateIdentifier {
                    kind: "表情踏板".to_string(),
                    id: pedal.id.clone(),
                });
            }
        }

        let mut group_ids = BTreeSet::new();
        for group in &self.radio_groups {
            group.validate()?;
            if !group_ids.insert(group.id.as_str()) {
                return Err(FootswitchSpecError::DuplicateIdentifier {
                    kind: "互斥踏板组".to_string(),
                    id: group.id.clone(),
                });
            }
            for member in &group.member_ids {
                if !switch_ids.contains(member.as_str()) {
                    return Err(FootswitchSpecError::UnknownReference {
                        kind: "脚踏开关".to_string(),
                        id: member.clone(),
                    });
                }
            }
        }

        for sw in &self.footswitches {
            if let Some(group_id) = &sw.radio_group_id {
                if !group_ids.contains(group_id.as_str()) {
                    return Err(FootswitchSpecError::UnknownReference {
                        kind: "互斥踏板组".to_string(),
                        id: group_id.clone(),
                    });
                }
            }
        }

        let mut chord_ids = BTreeSet::new();
        for chord in &self.chords {
            chord.validate()?;
            if !chord_ids.insert(chord.id.as_str()) {
                return Err(FootswitchSpecError::DuplicateIdentifier {
                    kind: "组合踏板".to_string(),
                    id: chord.id.clone(),
                });
            }
            for member in &chord.member_ids {
                if !switch_ids.contains(member.as_str()) {
                    return Err(FootswitchSpecError::UnknownReference {
                        kind: "脚踏开关".to_string(),
                        id: member.clone(),
                    });
                }
            }
        }

        let mut binding_ids = BTreeSet::new();
        for binding in &self.bindings {
            binding.validate()?;
            if !binding_ids.insert(binding.id.as_str()) {
                return Err(FootswitchSpecError::DuplicateIdentifier {
                    kind: "绑定路由".to_string(),
                    id: binding.id.clone(),
                });
            }
            match &binding.source {
                BindingSource::Footswitch { id, .. } => {
                    if !switch_ids.contains(id.as_str()) {
                        return Err(FootswitchSpecError::UnknownReference {
                            kind: "脚踏开关".to_string(),
                            id: id.clone(),
                        });
                    }
                }
                BindingSource::Chord { id } => {
                    if !chord_ids.contains(id.as_str()) {
                        return Err(FootswitchSpecError::UnknownReference {
                            kind: "组合踏板".to_string(),
                            id: id.clone(),
                        });
                    }
                }
                BindingSource::ExpressionPedal { id } => {
                    if !pedal_ids.contains(id.as_str()) {
                        return Err(FootswitchSpecError::UnknownReference {
                            kind: "表情踏板".to_string(),
                            id: id.clone(),
                        });
                    }
                }
                BindingSource::ToeSwitch { pedal_id, .. } => {
                    if !pedal_ids.contains(pedal_id.as_str()) {
                        return Err(FootswitchSpecError::UnknownReference {
                            kind: "表情踏板".to_string(),
                            id: pedal_id.clone(),
                        });
                    }
                }
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceHealth {
    Healthy,
    StuckPressed,
    Disconnected,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RoutedAction {
    SceneTrigger { scene_id: String },
    TapTempoSample { bpm_estimate: Option<f64> },
    LooperRecordOverdub { looper_id: String },
    BypassToggle { target_id: String },
    MacroParameter { macro_id: String, value: f64 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum AuditEventKind {
    Gesture {
        source_id: String,
        gesture: FootswitchGesture,
    },
    Chord {
        chord_id: String,
    },
    PedalValue {
        pedal_id: String,
        normalized_value: f64,
    },
    ActionDispatched {
        binding_id: String,
        action: RoutedAction,
    },
    BlockedByStageLock {
        source_id: String,
    },
    HealthChanged {
        device_id: String,
        health: DeviceHealth,
    },
    StageLockChanged {
        locked: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditEvent {
    pub timestamp_ms: u64,
    pub kind: AuditEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemSummary {
    pub footswitch_count: usize,
    pub expression_pedal_count: usize,
    pub radio_group_count: usize,
    pub chord_count: usize,
    pub binding_count: usize,
    pub stage_locked: bool,
    pub healthy_devices: usize,
    pub faulted_devices: usize,
    pub total_gestures_emitted: u64,
    pub total_actions_dispatched: u64,
    pub total_actions_blocked_by_lock: u64,
    pub audit_event_count: usize,
}

#[derive(Debug, Clone)]
struct FootswitchRuntime {
    config: FootswitchConfig,
    debounced_pressed: bool,
    candidate_pressed: Option<bool>,
    candidate_since_ms: u64,
    last_transition_ms: u64,
    last_seen_ms: u64,
    press_started_ms: Option<u64>,
    hold_active: bool,
    last_hold_repeat_ms: u64,
    pending_tap_at_ms: Option<u64>,
    latched_on: bool,
    health: DeviceHealth,
}

#[derive(Debug, Clone)]
struct ExpressionPedalRuntime {
    config: ExpressionPedalConfig,
    last_raw: u16,
    target_value: f64,
    filtered_value: f64,
    last_emitted_value: f64,
    toe_engaged: bool,
    last_seen_ms: u64,
    health: DeviceHealth,
}

#[derive(Debug, Clone)]
struct ChordRuntime {
    spec: ChordSpec,
    active: bool,
    last_triggered_ms: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct FootswitchRuntimeEngine {
    spec: FootswitchSystemSpec,
    switches: BTreeMap<String, FootswitchRuntime>,
    pedals: BTreeMap<String, ExpressionPedalRuntime>,
    radio_groups: BTreeMap<String, RadioGroupSpec>,
    radio_active: BTreeMap<String, Option<String>>,
    chords: BTreeMap<String, ChordRuntime>,
    current_time_ms: u64,
    stage_locked: bool,
    tap_tempo_samples_ms: Vec<u64>,
    audit_log: Vec<AuditEvent>,
    total_gestures_emitted: u64,
    total_actions_dispatched: u64,
    total_actions_blocked_by_lock: u64,
}

impl FootswitchRuntimeEngine {
    pub fn new(spec: FootswitchSystemSpec) -> Result<Self, FootswitchSpecError> {
        spec.validate()?;

        let mut switches = BTreeMap::new();
        for cfg in &spec.footswitches {
            switches.insert(
                cfg.id.clone(),
                FootswitchRuntime {
                    config: cfg.clone(),
                    debounced_pressed: false,
                    candidate_pressed: None,
                    candidate_since_ms: 0,
                    last_transition_ms: 0,
                    last_seen_ms: 0,
                    press_started_ms: None,
                    hold_active: false,
                    last_hold_repeat_ms: 0,
                    pending_tap_at_ms: None,
                    latched_on: false,
                    health: DeviceHealth::Healthy,
                },
            );
        }

        let mut pedals = BTreeMap::new();
        for cfg in &spec.expression_pedals {
            pedals.insert(
                cfg.id.clone(),
                ExpressionPedalRuntime {
                    config: cfg.clone(),
                    last_raw: if cfg.invert_polarity {
                        cfg.toe_max
                    } else {
                        cfg.heel_min
                    },
                    target_value: 0.0,
                    filtered_value: 0.0,
                    last_emitted_value: 0.0,
                    toe_engaged: false,
                    last_seen_ms: 0,
                    health: DeviceHealth::Healthy,
                },
            );
        }

        let mut radio_groups = BTreeMap::new();
        let mut radio_active = BTreeMap::new();
        for group in &spec.radio_groups {
            radio_groups.insert(group.id.clone(), group.clone());
            radio_active.insert(group.id.clone(), group.default_active_id.clone());
            if let Some(default_id) = &group.default_active_id {
                if let Some(sw) = switches.get_mut(default_id) {
                    sw.latched_on = true;
                }
            }
        }

        let mut chords = BTreeMap::new();
        for chord in &spec.chords {
            chords.insert(
                chord.id.clone(),
                ChordRuntime {
                    spec: chord.clone(),
                    active: false,
                    last_triggered_ms: None,
                },
            );
        }

        Ok(Self {
            spec,
            switches,
            pedals,
            radio_groups,
            radio_active,
            chords,
            current_time_ms: 0,
            stage_locked: false,
            tap_tempo_samples_ms: Vec::new(),
            audit_log: Vec::new(),
            total_gestures_emitted: 0,
            total_actions_dispatched: 0,
            total_actions_blocked_by_lock: 0,
        })
    }

    pub fn set_stage_lock(&mut self, locked: bool) {
        if self.stage_locked != locked {
            self.stage_locked = locked;
            self.record_audit(AuditEventKind::StageLockChanged { locked });
        }
    }

    pub fn is_stage_locked(&self) -> bool {
        self.stage_locked
    }

    pub fn current_time_ms(&self) -> u64 {
        self.current_time_ms
    }

    pub fn is_switch_latched(&self, id: &str) -> Result<bool, FootswitchSpecError> {
        let sw = self
            .switches
            .get(id)
            .ok_or_else(|| FootswitchSpecError::UnknownReference {
                kind: "脚踏开关".to_string(),
                id: id.to_string(),
            })?;
        Ok(sw.latched_on)
    }

    pub fn radio_group_active(&self, group_id: &str) -> Result<Option<&str>, FootswitchSpecError> {
        let active = self.radio_active.get(group_id).ok_or_else(|| {
            FootswitchSpecError::UnknownReference {
                kind: "互斥踏板组".to_string(),
                id: group_id.to_string(),
            }
        })?;
        Ok(active.as_deref())
    }

    pub fn pedal_value(&self, pedal_id: &str) -> Result<f64, FootswitchSpecError> {
        let pedal =
            self.pedals
                .get(pedal_id)
                .ok_or_else(|| FootswitchSpecError::UnknownReference {
                    kind: "表情踏板".to_string(),
                    id: pedal_id.to_string(),
                })?;
        Ok(pedal.last_emitted_value)
    }

    pub fn pedal_toe_engaged(&self, pedal_id: &str) -> Result<bool, FootswitchSpecError> {
        let pedal =
            self.pedals
                .get(pedal_id)
                .ok_or_else(|| FootswitchSpecError::UnknownReference {
                    kind: "表情踏板".to_string(),
                    id: pedal_id.to_string(),
                })?;
        Ok(pedal.toe_engaged)
    }

    pub fn device_health(&self, id: &str) -> Result<DeviceHealth, FootswitchSpecError> {
        if let Some(sw) = self.switches.get(id) {
            return Ok(sw.health);
        }
        if let Some(pedal) = self.pedals.get(id) {
            return Ok(pedal.health);
        }
        Err(FootswitchSpecError::UnknownReference {
            kind: "设备".to_string(),
            id: id.to_string(),
        })
    }

    pub fn audit_log(&self) -> &[AuditEvent] {
        &self.audit_log
    }

    pub fn summary(&self) -> SystemSummary {
        let mut healthy_devices = 0usize;
        let mut faulted_devices = 0usize;
        for sw in self.switches.values() {
            if sw.health == DeviceHealth::Healthy {
                healthy_devices += 1;
            } else {
                faulted_devices += 1;
            }
        }
        for pedal in self.pedals.values() {
            if pedal.health == DeviceHealth::Healthy {
                healthy_devices += 1;
            } else {
                faulted_devices += 1;
            }
        }
        SystemSummary {
            footswitch_count: self.switches.len(),
            expression_pedal_count: self.pedals.len(),
            radio_group_count: self.radio_groups.len(),
            chord_count: self.chords.len(),
            binding_count: self.spec.bindings.len(),
            stage_locked: self.stage_locked,
            healthy_devices,
            faulted_devices,
            total_gestures_emitted: self.total_gestures_emitted,
            total_actions_dispatched: self.total_actions_dispatched,
            total_actions_blocked_by_lock: self.total_actions_blocked_by_lock,
            audit_event_count: self.audit_log.len(),
        }
    }

    pub fn sample_footswitch(
        &mut self,
        id: &str,
        raw_contact_closed: bool,
        timestamp_ms: u64,
    ) -> Result<Vec<RoutedAction>, FootswitchSpecError> {
        self.advance_time_only(timestamp_ms)?;
        let Some(sw) = self.switches.get_mut(id) else {
            return Err(FootswitchSpecError::UnknownReference {
                kind: "脚踏开关".to_string(),
                id: id.to_string(),
            });
        };

        let logical_pressed = match sw.config.polarity {
            ContactPolarity::NormallyOpen => raw_contact_closed,
            ContactPolarity::NormallyClosed => !raw_contact_closed,
        };
        sw.last_seen_ms = timestamp_ms;
        let recovered = sw.health == DeviceHealth::Disconnected;
        if recovered {
            sw.health = DeviceHealth::Healthy;
        }
        if logical_pressed == sw.debounced_pressed {
            sw.candidate_pressed = None;
        } else {
            match sw.candidate_pressed {
                Some(candidate) if candidate == logical_pressed => {}
                _ => {
                    sw.candidate_pressed = Some(logical_pressed);
                    sw.candidate_since_ms = timestamp_ms;
                }
            }
        }
        let debounce_ms = sw.config.debounce_ms;
        if recovered {
            self.record_audit(AuditEventKind::HealthChanged {
                device_id: id.to_string(),
                health: DeviceHealth::Healthy,
            });
        }
        if debounce_ms == 0 {
            return self.tick(timestamp_ms);
        }
        Ok(Vec::new())
    }

    pub fn sample_expression_pedal(
        &mut self,
        id: &str,
        raw_value: u16,
        timestamp_ms: u64,
    ) -> Result<Vec<RoutedAction>, FootswitchSpecError> {
        self.advance_time_only(timestamp_ms)?;
        let Some(pedal) = self.pedals.get_mut(id) else {
            return Err(FootswitchSpecError::UnknownReference {
                kind: "表情踏板".to_string(),
                id: id.to_string(),
            });
        };
        let target = pedal.config.calibrate_normalized(raw_value)?;
        pedal.last_raw = raw_value;
        pedal.target_value = target;
        pedal.last_seen_ms = timestamp_ms;
        let recovered = pedal.health == DeviceHealth::Disconnected;
        if recovered {
            pedal.health = DeviceHealth::Healthy;
        }
        if recovered {
            self.record_audit(AuditEventKind::HealthChanged {
                device_id: id.to_string(),
                health: DeviceHealth::Healthy,
            });
        }
        Ok(Vec::new())
    }

    pub fn tick(&mut self, timestamp_ms: u64) -> Result<Vec<RoutedAction>, FootswitchSpecError> {
        let dt_ms = self.advance_time_only(timestamp_ms)?;
        let mut emitted_gestures: Vec<(String, FootswitchGesture)> = Vec::new();
        let mut health_changes: Vec<(String, DeviceHealth)> = Vec::new();

        let switch_ids: Vec<String> = self.switches.keys().cloned().collect();
        for id in &switch_ids {
            if let Some(sw) = self.switches.get_mut(id) {
                if let Some(candidate) = sw.candidate_pressed {
                    if timestamp_ms.saturating_sub(sw.candidate_since_ms) >= sw.config.debounce_ms {
                        sw.candidate_pressed = None;
                        if candidate != sw.debounced_pressed {
                            sw.debounced_pressed = candidate;
                            sw.last_transition_ms = timestamp_ms;
                            if candidate {
                                sw.press_started_ms = Some(timestamp_ms);
                                sw.hold_active = false;
                                sw.last_hold_repeat_ms = timestamp_ms;
                                emitted_gestures.push((id.clone(), FootswitchGesture::Press));
                                if sw.config.trigger_timing == TriggerTiming::OnPress
                                    && sw.config.mode == SwitchMode::Momentary
                                    && sw.config.double_tap_window_ms == 0
                                {
                                    emitted_gestures.push((id.clone(), FootswitchGesture::Tap));
                                }
                            } else {
                                let was_hold = sw.hold_active;
                                sw.press_started_ms = None;
                                sw.hold_active = false;
                                if sw.health == DeviceHealth::StuckPressed {
                                    sw.health = DeviceHealth::Healthy;
                                    health_changes.push((id.clone(), DeviceHealth::Healthy));
                                }
                                emitted_gestures.push((id.clone(), FootswitchGesture::Release));
                                if was_hold {
                                    emitted_gestures
                                        .push((id.clone(), FootswitchGesture::HoldRelease));
                                } else if sw.config.mode == SwitchMode::Momentary {
                                    if sw.config.double_tap_window_ms > 0 {
                                        if let Some(prev_tap) = sw.pending_tap_at_ms {
                                            if timestamp_ms.saturating_sub(prev_tap)
                                                <= sw.config.double_tap_window_ms
                                            {
                                                sw.pending_tap_at_ms = None;
                                                emitted_gestures.push((
                                                    id.clone(),
                                                    FootswitchGesture::DoubleTap,
                                                ));
                                            } else {
                                                sw.pending_tap_at_ms = Some(timestamp_ms);
                                            }
                                        } else {
                                            sw.pending_tap_at_ms = Some(timestamp_ms);
                                        }
                                    } else if sw.config.trigger_timing == TriggerTiming::OnRelease {
                                        emitted_gestures.push((id.clone(), FootswitchGesture::Tap));
                                    }
                                }
                            }
                        }
                    }
                }

                if sw.debounced_pressed {
                    if let Some(press_at) = sw.press_started_ms {
                        let held_ms = timestamp_ms.saturating_sub(press_at);
                        if !sw.hold_active && held_ms >= sw.config.hold_threshold_ms {
                            sw.hold_active = true;
                            sw.pending_tap_at_ms = None;
                            sw.last_hold_repeat_ms = timestamp_ms;
                            emitted_gestures.push((id.clone(), FootswitchGesture::HoldStart));
                        } else if sw.hold_active {
                            if let Some(repeat_ms) = sw.config.hold_repeat_ms {
                                if timestamp_ms.saturating_sub(sw.last_hold_repeat_ms) >= repeat_ms
                                {
                                    sw.last_hold_repeat_ms = timestamp_ms;
                                    emitted_gestures
                                        .push((id.clone(), FootswitchGesture::HoldRepeat));
                                }
                            }
                        }
                        if sw.health != DeviceHealth::StuckPressed
                            && held_ms >= sw.config.stuck_timeout_ms
                        {
                            sw.health = DeviceHealth::StuckPressed;
                            health_changes.push((id.clone(), DeviceHealth::StuckPressed));
                        }
                    }
                } else if let Some(prev_tap) = sw.pending_tap_at_ms {
                    if timestamp_ms.saturating_sub(prev_tap) > sw.config.double_tap_window_ms {
                        sw.pending_tap_at_ms = None;
                        emitted_gestures.push((id.clone(), FootswitchGesture::Tap));
                    }
                }

                if sw.health != DeviceHealth::Disconnected
                    && timestamp_ms.saturating_sub(sw.last_seen_ms)
                        >= sw.config.disconnect_timeout_ms
                {
                    sw.health = DeviceHealth::Disconnected;
                    health_changes.push((id.clone(), DeviceHealth::Disconnected));
                }
            }
        }

        let mut actions = Vec::new();

        for (device_id, health) in health_changes {
            self.record_audit(AuditEventKind::HealthChanged { device_id, health });
        }

        let mut latch_events: Vec<(String, FootswitchGesture)> = Vec::new();
        for (id, gesture) in &emitted_gestures {
            if *gesture == FootswitchGesture::Press {
                if let Some((mode, group_id_opt)) = self
                    .switches
                    .get(id)
                    .map(|sw| (sw.config.mode, sw.config.radio_group_id.clone()))
                {
                    if let Some(group_id) = group_id_opt {
                        self.apply_radio_group_press(&group_id, id, &mut latch_events);
                    } else if mode == SwitchMode::Latching {
                        if let Some(sw) = self.switches.get_mut(id) {
                            sw.latched_on = !sw.latched_on;
                            let latch_gesture = if sw.latched_on {
                                FootswitchGesture::LatchOn
                            } else {
                                FootswitchGesture::LatchOff
                            };
                            latch_events.push((id.clone(), latch_gesture));
                        }
                    }
                }
            }
        }

        emitted_gestures.extend(latch_events);

        for (id, gesture) in emitted_gestures {
            self.total_gestures_emitted += 1;
            self.record_audit(AuditEventKind::Gesture {
                source_id: id.clone(),
                gesture,
            });
            let source = BindingSource::Footswitch { id, gesture };
            self.dispatch_bindings(&source, None, &mut actions);
        }

        let triggered_chords = self.evaluate_chords(timestamp_ms);
        for chord_id in triggered_chords {
            self.total_gestures_emitted += 1;
            self.record_audit(AuditEventKind::Chord {
                chord_id: chord_id.clone(),
            });
            let source = BindingSource::Chord { id: chord_id };
            self.dispatch_bindings(&source, None, &mut actions);
        }

        let dt_sec = (dt_ms as f64) / 1000.0;
        let pedal_ids: Vec<String> = self.pedals.keys().cloned().collect();
        let mut pedal_updates: Vec<(String, f64)> = Vec::new();
        let mut toe_events: Vec<(String, bool)> = Vec::new();
        let mut pedal_health_changes: Vec<(String, DeviceHealth)> = Vec::new();

        for id in &pedal_ids {
            if let Some(pedal) = self.pedals.get_mut(id) {
                if dt_sec > 0.0 {
                    let max_delta = pedal.config.max_slew_per_sec * dt_sec;
                    let delta = pedal.target_value - pedal.filtered_value;
                    if delta.abs() <= max_delta {
                        pedal.filtered_value = pedal.target_value;
                    } else {
                        pedal.filtered_value += delta.signum() * max_delta;
                    }
                } else {
                    pedal.filtered_value = pedal.target_value;
                }
                pedal.filtered_value = pedal.filtered_value.clamp(0.0, 1.0);

                if (pedal.filtered_value - pedal.last_emitted_value).abs()
                    >= pedal.config.hysteresis
                    || ((pedal.filtered_value == 0.0 || pedal.filtered_value == 1.0)
                        && pedal.filtered_value != pedal.last_emitted_value)
                {
                    pedal.last_emitted_value = pedal.filtered_value;
                    pedal_updates.push((id.clone(), pedal.last_emitted_value));

                    if pedal.config.toe_switch.enabled {
                        if !pedal.toe_engaged
                            && pedal.last_emitted_value >= pedal.config.toe_switch.engage_threshold
                        {
                            pedal.toe_engaged = true;
                            toe_events.push((id.clone(), true));
                        } else if pedal.toe_engaged
                            && pedal.last_emitted_value <= pedal.config.toe_switch.release_threshold
                        {
                            pedal.toe_engaged = false;
                            toe_events.push((id.clone(), false));
                        }
                    }
                }

                if pedal.health != DeviceHealth::Disconnected
                    && timestamp_ms.saturating_sub(pedal.last_seen_ms)
                        >= pedal.config.disconnect_timeout_ms
                {
                    pedal.health = DeviceHealth::Disconnected;
                    pedal_health_changes.push((id.clone(), DeviceHealth::Disconnected));
                }
            }
        }

        for (device_id, health) in pedal_health_changes {
            self.record_audit(AuditEventKind::HealthChanged { device_id, health });
        }

        for (pedal_id, value) in pedal_updates {
            self.record_audit(AuditEventKind::PedalValue {
                pedal_id: pedal_id.clone(),
                normalized_value: value,
            });
            let source = BindingSource::ExpressionPedal { id: pedal_id };
            self.dispatch_bindings(&source, Some(value), &mut actions);
        }

        for (pedal_id, engaged) in toe_events {
            let gesture = if engaged {
                FootswitchGesture::ToeSwitchOn
            } else {
                FootswitchGesture::ToeSwitchOff
            };
            self.total_gestures_emitted += 1;
            self.record_audit(AuditEventKind::Gesture {
                source_id: pedal_id.clone(),
                gesture,
            });
            let source = BindingSource::ToeSwitch { pedal_id, engaged };
            self.dispatch_bindings(&source, None, &mut actions);
        }

        Ok(actions)
    }

    fn advance_time_only(&mut self, timestamp_ms: u64) -> Result<u64, FootswitchSpecError> {
        if timestamp_ms < self.current_time_ms {
            return Err(FootswitchSpecError::NonMonotonicTime {
                previous_ms: self.current_time_ms,
                current_ms: timestamp_ms,
            });
        }
        let dt = timestamp_ms - self.current_time_ms;
        self.current_time_ms = timestamp_ms;
        Ok(dt)
    }

    fn apply_radio_group_press(
        &mut self,
        group_id: &str,
        pressed_id: &str,
        events: &mut Vec<(String, FootswitchGesture)>,
    ) {
        let Some(group) = self.radio_groups.get(group_id).cloned() else {
            return;
        };
        let current_active = self.radio_active.get(group_id).cloned().flatten();
        if current_active.as_deref() == Some(pressed_id) {
            if group.allow_none_active {
                if let Some(sw) = self.switches.get_mut(pressed_id) {
                    sw.latched_on = false;
                }
                self.radio_active.insert(group_id.to_string(), None);
                events.push((pressed_id.to_string(), FootswitchGesture::LatchOff));
            }
            return;
        }
        if let Some(prev_id) = current_active {
            if let Some(prev_sw) = self.switches.get_mut(&prev_id) {
                prev_sw.latched_on = false;
            }
            events.push((prev_id, FootswitchGesture::LatchOff));
        }
        if let Some(next_sw) = self.switches.get_mut(pressed_id) {
            next_sw.latched_on = true;
        }
        self.radio_active
            .insert(group_id.to_string(), Some(pressed_id.to_string()));
        events.push((pressed_id.to_string(), FootswitchGesture::LatchOn));
    }

    fn evaluate_chords(&mut self, timestamp_ms: u64) -> Vec<String> {
        let mut triggered = Vec::new();
        for (chord_id, chord) in &mut self.chords {
            let mut all_pressed = true;
            let mut min_start = u64::MAX;
            let mut max_start = 0u64;
            for member_id in &chord.spec.member_ids {
                if let Some(sw) = self.switches.get(member_id) {
                    if let (true, Some(started_at)) = (sw.debounced_pressed, sw.press_started_ms) {
                        min_start = min_start.min(started_at);
                        max_start = max_start.max(started_at);
                    } else {
                        all_pressed = false;
                        break;
                    }
                } else {
                    all_pressed = false;
                    break;
                }
            }
            if all_pressed {
                if !chord.active && max_start.saturating_sub(min_start) <= chord.spec.window_ms {
                    chord.active = true;
                    chord.last_triggered_ms = Some(timestamp_ms);
                    triggered.push(chord_id.clone());
                }
            } else {
                chord.active = false;
            }
        }
        triggered
    }

    fn dispatch_bindings(
        &mut self,
        source: &BindingSource,
        continuous_value: Option<f64>,
        out_actions: &mut Vec<RoutedAction>,
    ) {
        let matched: Vec<BindingRoute> = self
            .spec
            .bindings
            .iter()
            .filter(|b| &b.source == source)
            .cloned()
            .collect();

        for binding in matched {
            if self.stage_locked && !binding.bypass_stage_lock {
                self.total_actions_blocked_by_lock += 1;
                self.record_audit(AuditEventKind::BlockedByStageLock {
                    source_id: binding_source_id(source),
                });
                continue;
            }
            let action = match binding.target {
                BindingTarget::SceneTrigger { scene_id } => RoutedAction::SceneTrigger { scene_id },
                BindingTarget::TapTempoSample => {
                    let bpm_estimate = self.record_tap_tempo_sample();
                    RoutedAction::TapTempoSample { bpm_estimate }
                }
                BindingTarget::LooperRecordOverdub { looper_id } => {
                    RoutedAction::LooperRecordOverdub { looper_id }
                }
                BindingTarget::BypassToggle { target_id } => {
                    RoutedAction::BypassToggle { target_id }
                }
                BindingTarget::MacroParameter {
                    macro_id,
                    min_value,
                    max_value,
                } => {
                    let t = continuous_value.unwrap_or(1.0).clamp(0.0, 1.0);
                    let value =
                        (min_value + (max_value - min_value) * t).clamp(min_value, max_value);
                    RoutedAction::MacroParameter { macro_id, value }
                }
            };
            self.total_actions_dispatched += 1;
            self.record_audit(AuditEventKind::ActionDispatched {
                binding_id: binding.id,
                action: action.clone(),
            });
            out_actions.push(action);
        }
    }

    fn record_tap_tempo_sample(&mut self) -> Option<f64> {
        let now = self.current_time_ms;
        if let Some(&prev) = self.tap_tempo_samples_ms.last() {
            if now.saturating_sub(prev) > 3_000 {
                self.tap_tempo_samples_ms.clear();
            }
        }
        self.tap_tempo_samples_ms.push(now);
        if self.tap_tempo_samples_ms.len() > MAX_TAP_TEMPO_SAMPLES {
            self.tap_tempo_samples_ms.remove(0);
        }
        if self.tap_tempo_samples_ms.len() < 2 {
            return None;
        }
        let mut total_interval = 0u64;
        let mut count = 0u64;
        for pair in self.tap_tempo_samples_ms.windows(2) {
            let interval = pair[1].saturating_sub(pair[0]);
            if interval > 0 {
                total_interval += interval;
                count += 1;
            }
        }
        if count == 0 {
            return None;
        }
        let avg_ms = (total_interval as f64) / (count as f64);
        Some(60_000.0 / avg_ms)
    }

    fn record_audit(&mut self, kind: AuditEventKind) {
        if self.audit_log.len() >= self.spec.max_audit_events {
            self.audit_log.remove(0);
        }
        self.audit_log.push(AuditEvent {
            timestamp_ms: self.current_time_ms,
            kind,
        });
    }
}

fn ensure_non_empty(value: &str, field: &str) -> Result<(), FootswitchSpecError> {
    if value.trim().is_empty() {
        return Err(FootswitchSpecError::EmptyIdentifier {
            field: field.to_string(),
        });
    }
    Ok(())
}

fn binding_source_id(source: &BindingSource) -> String {
    match source {
        BindingSource::Footswitch { id, .. } => id.clone(),
        BindingSource::Chord { id } => id.clone(),
        BindingSource::ExpressionPedal { id } => id.clone(),
        BindingSource::ToeSwitch { pedal_id, .. } => pedal_id.clone(),
    }
}

#[cfg(test)]
mod tests;
