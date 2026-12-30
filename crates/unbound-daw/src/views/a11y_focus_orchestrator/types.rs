use unbound_ui::math::Rect;

use crate::views::a11y_focus_orchestrator::copy::{
    COPY_ROLE_BUTTON, COPY_ROLE_GRID_CELL, COPY_ROLE_LIST_ITEM, COPY_ROLE_MENU_ITEM,
    COPY_ROLE_SLIDER, COPY_ROLE_TAB, COPY_ROLE_TEXT_INPUT, COPY_ROLE_TOGGLE,
    COPY_ZONE_BOTTOM_DRAWER, COPY_ZONE_BROWSER, COPY_ZONE_INSPECTOR, COPY_ZONE_MIXER,
    COPY_ZONE_PIANO_ROLL, COPY_ZONE_TIMELINE, COPY_ZONE_TRACK_LIST, COPY_ZONE_TRANSPORT,
};

pub const MIN_FOCUS_TARGET_PX: f32 = 24.0;
pub const FOCUS_WORKSPACE_COUNT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum FocusWorkspace {
    #[default]
    Transport,
    Browser,
    TrackList,
    Timeline,
    PianoRoll,
    Mixer,
    BottomDrawer,
    Inspector,
}

impl FocusWorkspace {
    pub const ALL: [Self; FOCUS_WORKSPACE_COUNT] = [
        Self::Transport,
        Self::Browser,
        Self::TrackList,
        Self::Timeline,
        Self::PianoRoll,
        Self::Mixer,
        Self::BottomDrawer,
        Self::Inspector,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Transport => 0,
            Self::Browser => 1,
            Self::TrackList => 2,
            Self::Timeline => 3,
            Self::PianoRoll => 4,
            Self::Mixer => 5,
            Self::BottomDrawer => 6,
            Self::Inspector => 7,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Transport => Self::Browser,
            Self::Browser => Self::TrackList,
            Self::TrackList => Self::Timeline,
            Self::Timeline => Self::PianoRoll,
            Self::PianoRoll => Self::Mixer,
            Self::Mixer => Self::BottomDrawer,
            Self::BottomDrawer => Self::Inspector,
            Self::Inspector => Self::Transport,
        }
    }

    #[must_use]
    pub const fn previous(self) -> Self {
        match self {
            Self::Transport => Self::Inspector,
            Self::Browser => Self::Transport,
            Self::TrackList => Self::Browser,
            Self::Timeline => Self::TrackList,
            Self::PianoRoll => Self::Timeline,
            Self::Mixer => Self::PianoRoll,
            Self::BottomDrawer => Self::Mixer,
            Self::Inspector => Self::BottomDrawer,
        }
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Transport => COPY_ZONE_TRANSPORT,
            Self::Browser => COPY_ZONE_BROWSER,
            Self::TrackList => COPY_ZONE_TRACK_LIST,
            Self::Timeline => COPY_ZONE_TIMELINE,
            Self::PianoRoll => COPY_ZONE_PIANO_ROLL,
            Self::Mixer => COPY_ZONE_MIXER,
            Self::BottomDrawer => COPY_ZONE_BOTTOM_DRAWER,
            Self::Inspector => COPY_ZONE_INSPECTOR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum FocusControlRole {
    #[default]
    Button,
    Toggle,
    Slider,
    TextInput,
    GridCell,
    ListItem,
    Tab,
    MenuItem,
}

impl FocusControlRole {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Button => COPY_ROLE_BUTTON,
            Self::Toggle => COPY_ROLE_TOGGLE,
            Self::Slider => COPY_ROLE_SLIDER,
            Self::TextInput => COPY_ROLE_TEXT_INPUT,
            Self::GridCell => COPY_ROLE_GRID_CELL,
            Self::ListItem => COPY_ROLE_LIST_ITEM,
            Self::Tab => COPY_ROLE_TAB,
            Self::MenuItem => COPY_ROLE_MENU_ITEM,
        }
    }

    #[must_use]
    pub const fn is_text_input(self) -> bool {
        matches!(self, Self::TextInput)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct GridCoord {
    pub row: u16,
    pub col: u16,
}

impl GridCoord {
    #[must_use]
    pub const fn new(row: u16, col: u16) -> Self {
        Self { row, col }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NumericStepSpec {
    pub value: f32,
    pub min: f32,
    pub max: f32,
    pub coarse_step: f32,
    pub fine_step: f32,
    pub unit_label: &'static str,
}

impl NumericStepSpec {
    #[must_use]
    pub fn new(
        value: f32,
        min: f32,
        max: f32,
        coarse_step: f32,
        fine_step: f32,
        unit_label: &'static str,
    ) -> Self {
        let low = min.min(max);
        let high = min.max(max);
        Self {
            value: value.clamp(low, high),
            min: low,
            max: high,
            coarse_step: coarse_step.abs().max(0.001),
            fine_step: fine_step.abs().max(0.0001),
            unit_label,
        }
    }

    pub fn step(&mut self, delta_steps: i32, fine: bool) -> bool {
        if delta_steps == 0 {
            return false;
        }
        let step_size = if fine {
            self.fine_step
        } else {
            self.coarse_step
        };
        let next = (self.value + step_size * delta_steps as f32).clamp(self.min, self.max);
        let changed = (next - self.value).abs() > 1e-6;
        self.value = next;
        changed
    }

    #[must_use]
    pub fn formatted_value(&self) -> String {
        if self.unit_label.is_empty() {
            format!("{:.1}", self.value)
        } else {
            format!("{:.1} {}", self.value, self.unit_label)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FocusNode {
    pub id: String,
    pub workspace: FocusWorkspace,
    pub label: String,
    pub role: FocusControlRole,
    pub grid_pos: GridCoord,
    pub bounds: Rect,
    pub enabled: bool,
    pub visible: bool,
    pub numeric_step: Option<NumericStepSpec>,
}

impl FocusNode {
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        workspace: FocusWorkspace,
        label: impl Into<String>,
        role: FocusControlRole,
        grid_pos: GridCoord,
        bounds: Rect,
    ) -> Self {
        Self {
            id: id.into(),
            workspace,
            label: label.into(),
            role,
            grid_pos,
            bounds: enforce_min_focus_target(bounds),
            enabled: true,
            visible: true,
            numeric_step: None,
        }
    }

    #[must_use]
    pub fn with_numeric_step(mut self, spec: NumericStepSpec) -> Self {
        self.numeric_step = Some(spec);
        self
    }

    #[must_use]
    pub fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    #[must_use]
    pub fn is_focusable(&self) -> bool {
        self.enabled && self.visible
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct KeyModifiers {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub meta: bool,
}

impl KeyModifiers {
    pub const NONE: Self = Self {
        shift: false,
        ctrl: false,
        alt: false,
        meta: false,
    };

    pub const SHIFT: Self = Self {
        shift: true,
        ctrl: false,
        alt: false,
        meta: false,
    };

    pub const CTRL: Self = Self {
        shift: false,
        ctrl: true,
        alt: false,
        meta: false,
    };

    pub const META: Self = Self {
        shift: false,
        ctrl: false,
        alt: false,
        meta: true,
    };

    #[must_use]
    pub const fn has_primary_command(self) -> bool {
        self.ctrl || self.meta
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusKey {
    Tab,
    F6,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    Escape,
    Enter,
    Space,
    Character(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusKeyEvent {
    pub key: FocusKey,
    pub modifiers: KeyModifiers,
}

impl FocusKeyEvent {
    #[must_use]
    pub const fn new(key: FocusKey, modifiers: KeyModifiers) -> Self {
        Self { key, modifiers }
    }

    #[must_use]
    pub const fn plain(key: FocusKey) -> Self {
        Self {
            key,
            modifiers: KeyModifiers::NONE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModalTrapFrame {
    pub trap_id: String,
    pub title: String,
    pub node_ids: Vec<String>,
    pub restore_workspace: FocusWorkspace,
    pub restore_node_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteDisposition {
    FocusMoved {
        workspace: FocusWorkspace,
        node_id: String,
        workspace_changed: bool,
    },
    NumericAdjusted {
        node_id: String,
        formatted_value: String,
        fine: bool,
    },
    ModalTrapEntered {
        trap_id: String,
        focused_node_id: String,
    },
    ModalTrapExited {
        trap_id: String,
        restored_workspace: FocusWorkspace,
        restored_node_id: Option<String>,
    },
    SuppressedForTextInput {
        node_id: String,
    },
    PassThroughCommand,
    PassThroughShortcut,
    NoOp,
}

#[must_use]
pub fn enforce_min_focus_target(rect: Rect) -> Rect {
    let w = if rect.size.x.is_finite() {
        rect.size.x.max(MIN_FOCUS_TARGET_PX)
    } else {
        MIN_FOCUS_TARGET_PX
    };
    let h = if rect.size.y.is_finite() {
        rect.size.y.max(MIN_FOCUS_TARGET_PX)
    } else {
        MIN_FOCUS_TARGET_PX
    };
    let dw = (w - rect.size.x.max(0.0)) * 0.5;
    let dh = (h - rect.size.y.max(0.0)) * 0.5;
    let ox = if rect.origin.x.is_finite() {
        (rect.origin.x - dw).max(0.0)
    } else {
        0.0
    };
    let oy = if rect.origin.y.is_finite() {
        (rect.origin.y - dh).max(0.0)
    } else {
        0.0
    };
    Rect::new(ox, oy, w, h)
}
