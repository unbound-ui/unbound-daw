use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CanvasSurface {
    #[default]
    Timeline,
    PianoRoll,
    Mixer,
    AutomationCurve,
}

impl CanvasSurface {
    pub const ALL: [Self; 4] = [
        Self::Timeline,
        Self::PianoRoll,
        Self::Mixer,
        Self::AutomationCurve,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Timeline => "时间轴",
            Self::PianoRoll => "钢琴卷帘",
            Self::Mixer => "混音台",
            Self::AutomationCurve => "自动化曲线",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct ModifierState {
    pub alt: bool,
    pub shift: bool,
    pub ctrl: bool,
}

impl ModifierState {
    pub const NONE: Self = Self {
        alt: false,
        shift: false,
        ctrl: false,
    };
    pub const ALT: Self = Self {
        alt: true,
        shift: false,
        ctrl: false,
    };
    pub const SHIFT: Self = Self {
        alt: false,
        shift: true,
        ctrl: false,
    };
    pub const CTRL: Self = Self {
        alt: false,
        shift: false,
        ctrl: true,
    };
    pub const ALT_SHIFT: Self = Self {
        alt: true,
        shift: true,
        ctrl: false,
    };
    pub const CTRL_SHIFT: Self = Self {
        alt: false,
        shift: true,
        ctrl: true,
    };
    pub const ALT_CTRL: Self = Self {
        alt: true,
        shift: false,
        ctrl: true,
    };

    pub const fn is_empty(self) -> bool {
        !self.alt && !self.shift && !self.ctrl
    }

    pub const fn combo_label(self) -> &'static str {
        match (self.ctrl, self.alt, self.shift) {
            (false, false, false) => "无修饰键",
            (true, false, false) => "Ctrl",
            (false, true, false) => "Alt",
            (false, false, true) => "Shift",
            (true, true, false) => "Ctrl + Alt",
            (true, false, true) => "Ctrl + Shift",
            (false, true, true) => "Alt + Shift",
            (true, true, true) => "Ctrl + Alt + Shift",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseTrigger {
    Click,
    DoubleClick,
    Drag,
    Wheel,
}

impl MouseTrigger {
    pub const ALL: [Self; 4] = [Self::Click, Self::DoubleClick, Self::Drag, Self::Wheel];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Click => "单击",
            Self::DoubleClick => "双击",
            Self::Drag => "拖拽",
            Self::Wheel => "滚轮",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GestureIntent {
    DefaultEdit,
    CloneInPlace,
    TemporaryUnsnapAndUnlink,
    SlipEditContent,
    ResetToDefault,
    AxisLockDrag,
    FineTuneAdjust,
    RangeMultiSelect,
    TemporarySnapBypass,
    ToggleMultiSelect,
    HorizontalZoomAtCursor,
    VerticalTrackHeightZoom,
    HorizontalPan,
    VerticalScroll,
    ToggleCurveTension,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GestureBinding {
    pub surface: CanvasSurface,
    pub modifiers: ModifierState,
    pub trigger: MouseTrigger,
    pub intent: GestureIntent,
    pub label_zh: &'static str,
    pub hint_zh: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GestureResolution {
    pub intent: GestureIntent,
    pub label_zh: &'static str,
    pub hint_zh: &'static str,
    pub precision_multiplier: f64,
    pub bypass_snap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModifierHintItem {
    pub trigger_zh: &'static str,
    pub combo_zh: String,
    pub action_zh: &'static str,
    pub intent: GestureIntent,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("手势修饰符冲突: {surface:?} / {modifiers:?} / {trigger:?}")]
pub struct GestureConflictError {
    pub surface: CanvasSurface,
    pub modifiers: ModifierState,
    pub trigger: MouseTrigger,
    pub first_intent: GestureIntent,
    pub second_intent: GestureIntent,
}

const CANONICAL_BINDINGS: &[GestureBinding] = &[
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::NONE,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::DefaultEdit,
        label_zh: "吸附移动片段",
        hint_zh: "按当前网格移动或框选片段",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::CloneInPlace,
        label_zh: "原位克隆片段",
        hint_zh: "按住 Alt 拖拽以原位复制所选片段",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::ResetToDefault,
        label_zh: "复位增益与淡入淡出",
        hint_zh: "按住 Alt 单击将片段增益复位至默认零点",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::ALT_SHIFT,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::SlipEditContent,
        label_zh: "滑移片段内部内容",
        hint_zh: "保持边界不动，仅滑动音频或音符内部起点",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::AxisLockDrag,
        label_zh: "轴向锁定拖拽",
        hint_zh: "锁定水平时间或垂直换轨，防止误偏移",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::RangeMultiSelect,
        label_zh: "连续范围多选",
        hint_zh: "从上次选中项连续加选至当前片段",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::CTRL,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::TemporarySnapBypass,
        label_zh: "临时关闭吸附",
        hint_zh: "自由微调片段位置，松开后恢复吸附",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::CTRL,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::ToggleMultiSelect,
        label_zh: "增减离散多选",
        hint_zh: "独立切换当前片段的选中状态",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::CTRL,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::HorizontalZoomAtCursor,
        label_zh: "光标锚定水平缩放",
        hint_zh: "以鼠标位置为中心放大或缩小时间轴",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::VerticalTrackHeightZoom,
        label_zh: "垂直轨高缩放",
        hint_zh: "统一调整音轨显示高度",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::HorizontalPan,
        label_zh: "水平平移时间轴",
        hint_zh: "左右滚动时间轴视口",
    },
    GestureBinding {
        surface: CanvasSurface::Timeline,
        modifiers: ModifierState::NONE,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::VerticalScroll,
        label_zh: "垂直滚动音轨列表",
        hint_zh: "上下浏览音轨区域",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::NONE,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::DefaultEdit,
        label_zh: "吸附编辑音符",
        hint_zh: "按当前网格移动或拉长音符",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::CloneInPlace,
        label_zh: "原位克隆音符",
        hint_zh: "按住 Alt 拖拽以快速复制音符或和弦",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::ResetToDefault,
        label_zh: "复位音符力度",
        hint_zh: "将音符力度或表情点恢复至默认值",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::AxisLockDrag,
        label_zh: "轴向锁定移调或平移",
        hint_zh: "仅水平改时值或仅垂直改音高",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::RangeMultiSelect,
        label_zh: "连续加选音符",
        hint_zh: "扩大当前音符选区范围",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::CTRL,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::TemporarySnapBypass,
        label_zh: "临时关闭网格吸附",
        hint_zh: "自由微调音符起始与人性化偏移",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::CTRL,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::ToggleMultiSelect,
        label_zh: "增减音符多选",
        hint_zh: "点选切换单个音符的选中状态",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::CTRL,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::HorizontalZoomAtCursor,
        label_zh: "光标锚定水平缩放",
        hint_zh: "以指针位置为锚点缩放节拍网格",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::VerticalTrackHeightZoom,
        label_zh: "琴键行高缩放",
        hint_zh: "放大或缩小钢琴卷帘单键高度",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::HorizontalPan,
        label_zh: "水平平移卷帘",
        hint_zh: "左右平滑浏览乐句",
    },
    GestureBinding {
        surface: CanvasSurface::PianoRoll,
        modifiers: ModifierState::NONE,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::VerticalScroll,
        label_zh: "垂直滚动音域",
        hint_zh: "上下浏览高低八度",
    },
    GestureBinding {
        surface: CanvasSurface::Mixer,
        modifiers: ModifierState::NONE,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::DefaultEdit,
        label_zh: "调节推子与声像",
        hint_zh: "标准灵敏度调节轨道电平或声像",
    },
    GestureBinding {
        surface: CanvasSurface::Mixer,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::ResetToDefault,
        label_zh: "复位推子与声像至默认",
        hint_zh: "一键将电平归零或声像居中",
    },
    GestureBinding {
        surface: CanvasSurface::Mixer,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::TemporaryUnsnapAndUnlink,
        label_zh: "临时解除编组联动",
        hint_zh: "独立微调单轨推子而不影响同组轨道",
    },
    GestureBinding {
        surface: CanvasSurface::Mixer,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::FineTuneAdjust,
        label_zh: "精细微调十分之一速率",
        hint_zh: "以十分之一灵敏度精细调整电平与旋钮",
    },
    GestureBinding {
        surface: CanvasSurface::Mixer,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::RangeMultiSelect,
        label_zh: "连续选择多条通道",
        hint_zh: "连续选中相邻混音通道进行批量控制",
    },
    GestureBinding {
        surface: CanvasSurface::Mixer,
        modifiers: ModifierState::CTRL,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::ToggleMultiSelect,
        label_zh: "增减混音通道多选",
        hint_zh: "独立勾选或取消多条混音通道",
    },
    GestureBinding {
        surface: CanvasSurface::Mixer,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::HorizontalPan,
        label_zh: "水平浏览通道条",
        hint_zh: "左右滚动混音台通道区域",
    },
    GestureBinding {
        surface: CanvasSurface::Mixer,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::VerticalTrackHeightZoom,
        label_zh: "缩放推子行程高度",
        hint_zh: "调整混音台推子与表头显示高度",
    },
    GestureBinding {
        surface: CanvasSurface::AutomationCurve,
        modifiers: ModifierState::NONE,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::DefaultEdit,
        label_zh: "吸附拖动包络节点",
        hint_zh: "按网格水平对齐并调整参数值",
    },
    GestureBinding {
        surface: CanvasSurface::AutomationCurve,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::ResetToDefault,
        label_zh: "复位节点至默认参数值",
        hint_zh: "将自动化节点一键恢复为参数默认值",
    },
    GestureBinding {
        surface: CanvasSurface::AutomationCurve,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::ToggleCurveTension,
        label_zh: "调节曲线张力弯度",
        hint_zh: "按住 Alt 拖动线段平滑弯曲包络弧度",
    },
    GestureBinding {
        surface: CanvasSurface::AutomationCurve,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::FineTuneAdjust,
        label_zh: "精细微调节点数值",
        hint_zh: "以十分之一灵敏度精确控制参数值",
    },
    GestureBinding {
        surface: CanvasSurface::AutomationCurve,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::RangeMultiSelect,
        label_zh: "连续加选包络节点",
        hint_zh: "批量选中时间区间内的自动化节点",
    },
    GestureBinding {
        surface: CanvasSurface::AutomationCurve,
        modifiers: ModifierState::CTRL,
        trigger: MouseTrigger::Drag,
        intent: GestureIntent::TemporarySnapBypass,
        label_zh: "临时关闭网格吸附",
        hint_zh: "无网格束缚自由定位包络节点",
    },
    GestureBinding {
        surface: CanvasSurface::AutomationCurve,
        modifiers: ModifierState::CTRL,
        trigger: MouseTrigger::Click,
        intent: GestureIntent::ToggleMultiSelect,
        label_zh: "增减包络节点多选",
        hint_zh: "点选切换单个自动化节点的选中状态",
    },
    GestureBinding {
        surface: CanvasSurface::AutomationCurve,
        modifiers: ModifierState::CTRL,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::HorizontalZoomAtCursor,
        label_zh: "光标锚定水平缩放",
        hint_zh: "放大或缩小自动化包络时间区间",
    },
    GestureBinding {
        surface: CanvasSurface::AutomationCurve,
        modifiers: ModifierState::ALT,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::VerticalTrackHeightZoom,
        label_zh: "缩放自动化泳道高度",
        hint_zh: "调整参数曲线泳道的纵向高度",
    },
    GestureBinding {
        surface: CanvasSurface::AutomationCurve,
        modifiers: ModifierState::SHIFT,
        trigger: MouseTrigger::Wheel,
        intent: GestureIntent::HorizontalPan,
        label_zh: "水平平移包络视口",
        hint_zh: "左右平滑浏览自动化曲线",
    },
];

#[derive(Debug, Clone, Default)]
pub struct GestureBus;

impl GestureBus {
    pub fn new() -> Self {
        Self
    }

    pub fn bindings(&self) -> &'static [GestureBinding] {
        CANONICAL_BINDINGS
    }

    pub fn bindings_for_surface(&self, surface: CanvasSurface) -> Vec<GestureBinding> {
        CANONICAL_BINDINGS
            .iter()
            .copied()
            .filter(|b| b.surface == surface)
            .collect()
    }

    pub fn validate_zero_conflicts(&self) -> Result<(), GestureConflictError> {
        let mut seen: BTreeMap<(CanvasSurface, ModifierState, MouseTrigger), GestureIntent> =
            BTreeMap::new();
        for binding in CANONICAL_BINDINGS {
            let key = (binding.surface, binding.modifiers, binding.trigger);
            if let Some(&prev) = seen.get(&key) {
                return Err(GestureConflictError {
                    surface: binding.surface,
                    modifiers: binding.modifiers,
                    trigger: binding.trigger,
                    first_intent: prev,
                    second_intent: binding.intent,
                });
            }
            seen.insert(key, binding.intent);
        }
        Ok(())
    }

    pub fn alt_coverage_ratio(&self) -> f64 {
        let covered = CanvasSurface::ALL
            .iter()
            .filter(|&&surface| {
                CANONICAL_BINDINGS
                    .iter()
                    .any(|b| b.surface == surface && b.modifiers.alt)
            })
            .count();
        (covered as f64) / (CanvasSurface::ALL.len() as f64)
    }

    pub fn resolve(
        &self,
        surface: CanvasSurface,
        modifiers: ModifierState,
        trigger: MouseTrigger,
    ) -> GestureResolution {
        if let Some(binding) = CANONICAL_BINDINGS
            .iter()
            .find(|b| b.surface == surface && b.modifiers == modifiers && b.trigger == trigger)
        {
            return Self::resolution_from_binding(binding);
        }

        if let Some(binding) = CANONICAL_BINDINGS.iter().find(|b| {
            b.surface == surface && b.modifiers == ModifierState::NONE && b.trigger == trigger
        }) {
            return Self::resolution_from_binding(binding);
        }

        GestureResolution {
            intent: GestureIntent::DefaultEdit,
            label_zh: "默认编辑",
            hint_zh: "常规鼠标交互操作",
            precision_multiplier: 1.0,
            bypass_snap: false,
        }
    }

    fn resolution_from_binding(binding: &GestureBinding) -> GestureResolution {
        let precision_multiplier = match binding.intent {
            GestureIntent::FineTuneAdjust => 0.1,
            _ => 1.0,
        };
        let bypass_snap = matches!(
            binding.intent,
            GestureIntent::TemporarySnapBypass | GestureIntent::TemporaryUnsnapAndUnlink
        );
        GestureResolution {
            intent: binding.intent,
            label_zh: binding.label_zh,
            hint_zh: binding.hint_zh,
            precision_multiplier,
            bypass_snap,
        }
    }

    pub fn active_modifier_hints(
        &self,
        surface: CanvasSurface,
        modifiers: ModifierState,
    ) -> Vec<ModifierHintItem> {
        let matched: Vec<ModifierHintItem> = CANONICAL_BINDINGS
            .iter()
            .filter(|b| b.surface == surface && b.modifiers == modifiers)
            .map(|b| ModifierHintItem {
                trigger_zh: b.trigger.label_zh(),
                combo_zh: if modifiers.is_empty() {
                    b.trigger.label_zh().to_string()
                } else {
                    format!("{} + {}", modifiers.combo_label(), b.trigger.label_zh())
                },
                action_zh: b.label_zh,
                intent: b.intent,
            })
            .collect();

        if !matched.is_empty() {
            return matched;
        }

        let defaults = [
            ModifierState::ALT,
            ModifierState::SHIFT,
            ModifierState::CTRL,
        ];
        let mut fallback = Vec::new();
        for m in defaults {
            if let Some(b) = CANONICAL_BINDINGS
                .iter()
                .find(|b| {
                    b.surface == surface && b.modifiers == m && b.trigger == MouseTrigger::Drag
                })
                .or_else(|| {
                    CANONICAL_BINDINGS
                        .iter()
                        .find(|b| b.surface == surface && b.modifiers == m)
                })
            {
                fallback.push(ModifierHintItem {
                    trigger_zh: b.trigger.label_zh(),
                    combo_zh: format!("{} + {}", b.modifiers.combo_label(), b.trigger.label_zh()),
                    action_zh: b.label_zh,
                    intent: b.intent,
                });
            }
        }
        fallback
    }
}
