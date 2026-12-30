pub mod auditor;
pub mod copy;
pub mod focus_ring;
pub mod live_region;
pub mod semantic_catalog;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{
    BadgeDesc, ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, TextStyle, ui_key,
};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::{ThemeKind, Token};

use crate::views::a11y_keyboard::auditor::{A11yAuditReport, audit_full_a11y_suite};
use crate::views::a11y_keyboard::copy::{
    COPY_A11Y_ACC_CANVAS, COPY_A11Y_ACC_LIVE_REGION, COPY_A11Y_ACC_ROOT, COPY_A11Y_ACC_ZONE_BAR,
    COPY_A11Y_AUDIT_FAIL, COPY_A11Y_AUDIT_PASS, COPY_A11Y_BTN_CYCLE_CONTRAST,
    COPY_A11Y_BTN_EXIT_TRAP, COPY_A11Y_BTN_NEXT_NODE, COPY_A11Y_BTN_NEXT_ZONE,
    COPY_A11Y_BTN_PREV_NODE, COPY_A11Y_BTN_PREV_ZONE, COPY_A11Y_BTN_TOGGLE_TRAP,
    COPY_A11Y_HINT_ACTIVATE, COPY_A11Y_HINT_ESC, COPY_A11Y_HINT_F6, COPY_A11Y_HINT_TAB,
    COPY_A11Y_LIVE_REGION_EMPTY, COPY_A11Y_LIVE_REGION_HEADING, COPY_A11Y_MODAL_EXPORT_CANCEL,
    COPY_A11Y_MODAL_EXPORT_CONFIRM, COPY_A11Y_MODAL_EXPORT_FORMAT, COPY_A11Y_MODAL_EXPORT_TITLE,
    COPY_A11Y_STATUS_SHORTCUT_ACTIVE, COPY_A11Y_STATUS_SHORTCUT_SUPPRESSED,
    COPY_A11Y_STATUS_TRAP_ACTIVE, COPY_A11Y_STATUS_TRAP_INACTIVE, COPY_A11Y_SUBTITLE,
    COPY_A11Y_TITLE, format_bpm_value, format_db_value, format_focus_announcement,
    format_modal_enter_announcement, format_modal_exit_announcement, format_pan_value,
    format_primitive_budget_badge, format_zone_announcement,
};
use crate::views::a11y_keyboard::focus_ring::{
    A11yContrastMode, ArrowDirection, FocusNode, FocusRingNavigator, FocusZone,
    MAX_FOCUS_RING_FRAME_PRIMITIVES, build_a11y_workspace_canvas_commands,
};
use crate::views::a11y_keyboard::live_region::{AnnouncementPriority, LiveRegionQueue};
use crate::views::shortcuts::{ShortcutKey, ShortcutModifiers};

pub const fn a11y_keyboard_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_A11Y_ROOT: u64 = a11y_keyboard_key("daw_m10_a11y_root");
pub const KEY_A11Y_HEADER: u64 = a11y_keyboard_key("daw_m10_a11y_header");
pub const KEY_A11Y_ZONE_BAR: u64 = a11y_keyboard_key("daw_m10_a11y_zone_bar");
pub const KEY_A11Y_CANVAS: u64 = a11y_keyboard_key("daw_m10_a11y_canvas");
pub const KEY_A11Y_LIVE_REGION: u64 = a11y_keyboard_key("daw_m10_a11y_live_region");
pub const KEY_A11Y_CONTROLS_BAR: u64 = a11y_keyboard_key("daw_m10_a11y_controls_bar");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A11yKeyCode {
    F6,
    Tab,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    Space,
    Enter,
    Escape,
    SingleChar(char),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct A11yKeyInput {
    pub key: A11yKeyCode,
    pub modifiers: ShortcutModifiers,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum A11ySemanticAction {
    FocusMoved { zone: FocusZone, node_id: String },
    ZoneChanged { zone: FocusZone, node_id: String },
    ActivatedControl { node_id: String },
    AdjustedNumericValue { node_id: String, value_text: String },
    EnteredModalTrap { trap_id: String },
    ExitedModalTrap { restored_node_id: Option<String> },
    SuppressedSingleKeyTransport { key: char },
    ForwardedSingleKeyTransport { key: char },
}

#[derive(Debug, Clone, PartialEq)]
pub struct A11yDispatchOutcome {
    pub consumed: bool,
    pub transport_shortcut_suppressed: bool,
    pub semantic_action: Option<A11ySemanticAction>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum A11yKeyboardAction {
    JumpZone(FocusZone),
    NextZone,
    PreviousZone,
    NextNode,
    PreviousNode,
    ToggleDemoModalTrap,
    ExitModalTrap,
    CycleContrastMode,
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct A11yKeyboardViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub canvas_size: Vec2,
    pub compact: bool,
}

impl A11yKeyboardViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let w = width.max(640.0);
        let h = height.max(480.0);
        let compact = w <= 1080.0 || h <= 740.0;
        let chrome_h = if compact { 216.0 } else { 236.0 };
        let canvas_w = (w - 32.0).max(480.0);
        let canvas_h = (h - chrome_h).clamp(260.0, 560.0);
        Self {
            viewport_width: w,
            viewport_height: h,
            scale_factor: scale_factor.clamp(1.0, 3.0),
            canvas_size: Vec2::new(canvas_w, canvas_h),
            compact,
        }
    }
}

#[derive(Debug, Clone)]
pub struct A11yKeyboardState {
    pub theme: ThemeKind,
    pub contrast_mode: A11yContrastMode,
    pub navigator: FocusRingNavigator,
    pub live_region: LiveRegionQueue,
    pub track1_fader_db: f32,
    pub project_bpm: f32,
    pub last_timestamp_ms: u64,
}

impl Default for A11yKeyboardState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl A11yKeyboardState {
    pub fn new(theme: ThemeKind) -> Self {
        let contrast_mode = A11yContrastMode::from_theme(theme);
        let track1_fader_db = -3.2;
        let project_bpm = 124.0;
        let navigator = build_default_daw_focus_navigator(track1_fader_db, project_bpm);
        let mut live_region = LiveRegionQueue::default();

        if let Some(node) = navigator.focused_node() {
            live_region.push(
                node.id.clone(),
                AnnouncementPriority::Polite,
                format_focus_announcement(&node.accessible_name, node.value_text.as_deref()),
                0,
            );
        }

        Self {
            theme,
            contrast_mode,
            navigator,
            live_region,
            track1_fader_db,
            project_bpm,
            last_timestamp_ms: 0,
        }
    }

    pub fn populated_for_showcase(theme: ThemeKind) -> Self {
        let mut state = Self::new(theme);
        let _ = state.navigator.focus_node("mixer.track_1.fader");
        if let Some(node) = state.navigator.focused_node().cloned() {
            state.live_region.push(
                node.id.clone(),
                AnnouncementPriority::Polite,
                format_focus_announcement(&node.accessible_name, node.value_text.as_deref()),
                300,
            );
        }
        state.last_timestamp_ms = 300;
        state
    }

    pub fn is_single_key_transport_suppressed(&self) -> bool {
        self.navigator.is_text_input_focused()
    }

    pub fn should_suppress_shortcut_key(
        &self,
        key: ShortcutKey,
        modifiers: ShortcutModifiers,
    ) -> bool {
        if !self.navigator.is_text_input_focused() {
            return false;
        }
        if modifiers.primary || modifiers.alt {
            return false;
        }
        matches!(
            key,
            ShortcutKey::Space
                | ShortcutKey::KeyR
                | ShortcutKey::KeyL
                | ShortcutKey::KeyM
                | ShortcutKey::KeyS
                | ShortcutKey::KeyA
                | ShortcutKey::KeyG
                | ShortcutKey::KeyK
                | ShortcutKey::KeyI
                | ShortcutKey::Digit0
                | ShortcutKey::Digit1
                | ShortcutKey::Digit2
                | ShortcutKey::Digit3
                | ShortcutKey::Digit4
        )
    }

    pub fn announce_focused_node(&mut self, timestamp_ms: u64, priority: AnnouncementPriority) {
        if let Some(node) = self.navigator.focused_node().cloned() {
            let msg = format_focus_announcement(&node.accessible_name, node.value_text.as_deref());
            self.live_region.push(node.id, priority, msg, timestamp_ms);
        }
    }

    pub fn enter_export_modal_trap(&mut self, timestamp_ms: u64) -> bool {
        if self.navigator.is_modal_trapped() {
            return false;
        }
        let modal_nodes = vec![
            FocusNode {
                id: "modal.export.format".to_string(),
                zone: FocusZone::Transport,
                accessible_name: COPY_A11Y_MODAL_EXPORT_FORMAT.to_string(),
                value_text: Some("无损波形 24 位".to_string()),
                bounds: Rect::new(0.0, 0.0, 240.0, 30.0),
                is_text_input: false,
                enabled: true,
                grid_row: 0,
                grid_col: 0,
            },
            FocusNode {
                id: "modal.export.confirm".to_string(),
                zone: FocusZone::Transport,
                accessible_name: COPY_A11Y_MODAL_EXPORT_CONFIRM.to_string(),
                value_text: None,
                bounds: Rect::new(0.0, 38.0, 240.0, 30.0),
                is_text_input: false,
                enabled: true,
                grid_row: 1,
                grid_col: 0,
            },
            FocusNode {
                id: "modal.export.cancel".to_string(),
                zone: FocusZone::Transport,
                accessible_name: COPY_A11Y_MODAL_EXPORT_CANCEL.to_string(),
                value_text: None,
                bounds: Rect::new(0.0, 76.0, 240.0, 30.0),
                is_text_input: false,
                enabled: true,
                grid_row: 2,
                grid_col: 0,
            },
        ];
        let outcome = self.navigator.push_focus_trap(
            "modal_export",
            COPY_A11Y_MODAL_EXPORT_TITLE,
            modal_nodes,
        );
        if outcome.changed {
            self.live_region.push(
                "modal_export",
                AnnouncementPriority::Assertive,
                format_modal_enter_announcement(COPY_A11Y_MODAL_EXPORT_TITLE),
                timestamp_ms,
            );
            true
        } else {
            false
        }
    }

    pub fn exit_modal_trap(&mut self, timestamp_ms: u64) -> Option<String> {
        let (_frame, outcome) = self.navigator.pop_focus_trap()?;
        let restored_name = self
            .navigator
            .focused_node()
            .map(|node| node.accessible_name.clone());
        self.live_region.push(
            "modal_exit",
            AnnouncementPriority::Assertive,
            format_modal_exit_announcement(restored_name.as_deref()),
            timestamp_ms,
        );
        outcome.focused_id
    }

    pub fn handle_key_input(&mut self, input: A11yKeyInput) -> A11yDispatchOutcome {
        self.last_timestamp_ms = input.timestamp_ms;
        match input.key {
            A11yKeyCode::F6 => {
                let outcome = self.navigator.cycle_zone(input.modifiers.shift);
                if outcome.changed {
                    let focused_name = self
                        .navigator
                        .focused_node()
                        .map(|n| n.accessible_name.clone());
                    self.live_region.push(
                        format!("zone.{:?}", outcome.current_zone),
                        AnnouncementPriority::Polite,
                        format_zone_announcement(
                            outcome.current_zone.label(),
                            focused_name.as_deref(),
                        ),
                        input.timestamp_ms,
                    );
                    if self.navigator.is_text_input_focused() {
                        self.live_region.push(
                            "text_input_guard",
                            AnnouncementPriority::Polite,
                            COPY_A11Y_STATUS_SHORTCUT_SUPPRESSED,
                            input.timestamp_ms,
                        );
                    }
                    A11yDispatchOutcome {
                        consumed: true,
                        transport_shortcut_suppressed: self.is_single_key_transport_suppressed(),
                        semantic_action: outcome.focused_id.map(|node_id| {
                            A11ySemanticAction::ZoneChanged {
                                zone: outcome.current_zone,
                                node_id,
                            }
                        }),
                    }
                } else {
                    A11yDispatchOutcome {
                        consumed: self.navigator.is_modal_trapped(),
                        transport_shortcut_suppressed: self.is_single_key_transport_suppressed(),
                        semantic_action: None,
                    }
                }
            }
            A11yKeyCode::Tab => {
                let outcome = self.navigator.step_tab(input.modifiers.shift);
                if outcome.changed {
                    self.announce_focused_node(input.timestamp_ms, AnnouncementPriority::Polite);
                }
                A11yDispatchOutcome {
                    consumed: outcome.changed,
                    transport_shortcut_suppressed: self.is_single_key_transport_suppressed(),
                    semantic_action: outcome.focused_id.map(|node_id| {
                        A11ySemanticAction::FocusMoved {
                            zone: outcome.current_zone,
                            node_id,
                        }
                    }),
                }
            }
            A11yKeyCode::ArrowUp
            | A11yKeyCode::ArrowDown
            | A11yKeyCode::ArrowLeft
            | A11yKeyCode::ArrowRight => {
                if self.navigator.focused_id() == Some("mixer.track_1.fader")
                    && matches!(input.key, A11yKeyCode::ArrowUp | A11yKeyCode::ArrowDown)
                {
                    let step = if input.modifiers.shift { 0.1 } else { 0.5 };
                    let delta = if input.key == A11yKeyCode::ArrowUp {
                        step
                    } else {
                        -step
                    };
                    self.track1_fader_db = (self.track1_fader_db + delta).clamp(-60.0, 6.0);
                    let formatted = format_db_value(self.track1_fader_db);
                    if let Some(node) = self.navigator.node_by_id_mut("mixer.track_1.fader") {
                        node.value_text = Some(formatted.clone());
                    }
                    self.announce_focused_node(input.timestamp_ms, AnnouncementPriority::Polite);
                    return A11yDispatchOutcome {
                        consumed: true,
                        transport_shortcut_suppressed: false,
                        semantic_action: Some(A11ySemanticAction::AdjustedNumericValue {
                            node_id: "mixer.track_1.fader".to_string(),
                            value_text: formatted,
                        }),
                    };
                }

                let dir = match input.key {
                    A11yKeyCode::ArrowUp => ArrowDirection::Up,
                    A11yKeyCode::ArrowDown => ArrowDirection::Down,
                    A11yKeyCode::ArrowLeft => ArrowDirection::Left,
                    _ => ArrowDirection::Right,
                };
                let outcome = self.navigator.step_arrow(dir);
                if outcome.changed {
                    self.announce_focused_node(input.timestamp_ms, AnnouncementPriority::Polite);
                }
                A11yDispatchOutcome {
                    consumed: outcome.changed,
                    transport_shortcut_suppressed: self.is_single_key_transport_suppressed(),
                    semantic_action: outcome.focused_id.map(|node_id| {
                        A11ySemanticAction::FocusMoved {
                            zone: outcome.current_zone,
                            node_id,
                        }
                    }),
                }
            }
            A11yKeyCode::Home | A11yKeyCode::End => {
                let outcome = self.navigator.jump_boundary(input.key == A11yKeyCode::End);
                if outcome.changed {
                    self.announce_focused_node(input.timestamp_ms, AnnouncementPriority::Polite);
                }
                A11yDispatchOutcome {
                    consumed: outcome.changed,
                    transport_shortcut_suppressed: self.is_single_key_transport_suppressed(),
                    semantic_action: outcome.focused_id.map(|node_id| {
                        A11ySemanticAction::FocusMoved {
                            zone: outcome.current_zone,
                            node_id,
                        }
                    }),
                }
            }
            A11yKeyCode::Escape => {
                if let Some(restored) = self.exit_modal_trap(input.timestamp_ms) {
                    return A11yDispatchOutcome {
                        consumed: true,
                        transport_shortcut_suppressed: self.is_single_key_transport_suppressed(),
                        semantic_action: Some(A11ySemanticAction::ExitedModalTrap {
                            restored_node_id: Some(restored),
                        }),
                    };
                }
                if self.navigator.is_text_input_focused() {
                    let outcome = self.navigator.focus_node("transport.play");
                    self.live_region.push(
                        "text_input_exit",
                        AnnouncementPriority::Polite,
                        COPY_A11Y_STATUS_SHORTCUT_ACTIVE,
                        input.timestamp_ms,
                    );
                    return A11yDispatchOutcome {
                        consumed: outcome.changed,
                        transport_shortcut_suppressed: false,
                        semantic_action: outcome.focused_id.map(|node_id| {
                            A11ySemanticAction::FocusMoved {
                                zone: outcome.current_zone,
                                node_id,
                            }
                        }),
                    };
                }
                A11yDispatchOutcome {
                    consumed: false,
                    transport_shortcut_suppressed: false,
                    semantic_action: None,
                }
            }
            A11yKeyCode::Space => {
                if self.navigator.is_text_input_focused() && !input.modifiers.primary {
                    return A11yDispatchOutcome {
                        consumed: false,
                        transport_shortcut_suppressed: true,
                        semantic_action: Some(A11ySemanticAction::SuppressedSingleKeyTransport {
                            key: ' ',
                        }),
                    };
                }
                if let Some(node_id) = self.navigator.focused_id().map(str::to_string) {
                    A11yDispatchOutcome {
                        consumed: true,
                        transport_shortcut_suppressed: false,
                        semantic_action: Some(A11ySemanticAction::ActivatedControl { node_id }),
                    }
                } else {
                    A11yDispatchOutcome {
                        consumed: false,
                        transport_shortcut_suppressed: false,
                        semantic_action: None,
                    }
                }
            }
            A11yKeyCode::Enter => {
                if let Some(node_id) = self.navigator.focused_id().map(str::to_string) {
                    if node_id == "modal.export.cancel" || node_id == "modal.export.confirm" {
                        let restored = self.exit_modal_trap(input.timestamp_ms);
                        return A11yDispatchOutcome {
                            consumed: true,
                            transport_shortcut_suppressed: self
                                .is_single_key_transport_suppressed(),
                            semantic_action: Some(A11ySemanticAction::ExitedModalTrap {
                                restored_node_id: restored,
                            }),
                        };
                    }
                    A11yDispatchOutcome {
                        consumed: true,
                        transport_shortcut_suppressed: self.is_single_key_transport_suppressed(),
                        semantic_action: Some(A11ySemanticAction::ActivatedControl { node_id }),
                    }
                } else {
                    A11yDispatchOutcome {
                        consumed: false,
                        transport_shortcut_suppressed: self.is_single_key_transport_suppressed(),
                        semantic_action: None,
                    }
                }
            }
            A11yKeyCode::SingleChar(ch) => {
                let lower = ch.to_ascii_lowercase();
                let is_transport_char =
                    matches!(lower, 'r' | 'l' | 'm' | 's' | 'a' | 'g' | 'k' | 't');
                if is_transport_char && !input.modifiers.primary && !input.modifiers.alt {
                    if self.navigator.is_text_input_focused() {
                        return A11yDispatchOutcome {
                            consumed: false,
                            transport_shortcut_suppressed: true,
                            semantic_action: Some(
                                A11ySemanticAction::SuppressedSingleKeyTransport { key: lower },
                            ),
                        };
                    }
                    return A11yDispatchOutcome {
                        consumed: true,
                        transport_shortcut_suppressed: false,
                        semantic_action: Some(A11ySemanticAction::ForwardedSingleKeyTransport {
                            key: lower,
                        }),
                    };
                }
                A11yDispatchOutcome {
                    consumed: false,
                    transport_shortcut_suppressed: self.is_single_key_transport_suppressed(),
                    semantic_action: None,
                }
            }
        }
    }

    pub fn apply_action(&mut self, action: A11yKeyboardAction) -> bool {
        let next_ts = self.last_timestamp_ms.saturating_add(300);
        self.last_timestamp_ms = next_ts;
        match action {
            A11yKeyboardAction::JumpZone(zone) => {
                let outcome = self.navigator.jump_to_zone(zone);
                if outcome.changed {
                    let focused_name = self
                        .navigator
                        .focused_node()
                        .map(|n| n.accessible_name.clone());
                    self.live_region.push(
                        format!("zone.{zone:?}"),
                        AnnouncementPriority::Polite,
                        format_zone_announcement(zone.label(), focused_name.as_deref()),
                        next_ts,
                    );
                }
                outcome.changed
            }
            A11yKeyboardAction::NextZone => {
                self.handle_key_input(A11yKeyInput {
                    key: A11yKeyCode::F6,
                    modifiers: ShortcutModifiers::NONE,
                    timestamp_ms: next_ts,
                })
                .consumed
            }
            A11yKeyboardAction::PreviousZone => {
                self.handle_key_input(A11yKeyInput {
                    key: A11yKeyCode::F6,
                    modifiers: ShortcutModifiers::SHIFT,
                    timestamp_ms: next_ts,
                })
                .consumed
            }
            A11yKeyboardAction::NextNode => {
                self.handle_key_input(A11yKeyInput {
                    key: A11yKeyCode::Tab,
                    modifiers: ShortcutModifiers::NONE,
                    timestamp_ms: next_ts,
                })
                .consumed
            }
            A11yKeyboardAction::PreviousNode => {
                self.handle_key_input(A11yKeyInput {
                    key: A11yKeyCode::Tab,
                    modifiers: ShortcutModifiers::SHIFT,
                    timestamp_ms: next_ts,
                })
                .consumed
            }
            A11yKeyboardAction::ToggleDemoModalTrap => {
                if self.navigator.is_modal_trapped() {
                    self.exit_modal_trap(next_ts).is_some()
                } else {
                    self.enter_export_modal_trap(next_ts)
                }
            }
            A11yKeyboardAction::ExitModalTrap => self.exit_modal_trap(next_ts).is_some(),
            A11yKeyboardAction::CycleContrastMode => {
                self.contrast_mode = self.contrast_mode.next();
                self.theme = self.contrast_mode.theme_kind();
                true
            }
            A11yKeyboardAction::SetTheme(theme) => {
                self.theme = theme;
                self.contrast_mode = A11yContrastMode::from_theme(theme);
                true
            }
        }
    }

    pub fn audit(&self) -> A11yAuditReport {
        audit_full_a11y_suite(&self.navigator)
    }
}

pub fn build_default_daw_focus_navigator(
    track1_fader_db: f32,
    project_bpm: f32,
) -> FocusRingNavigator {
    let mut nav = FocusRingNavigator::new();

    let entries: Vec<FocusNode> = vec![
        FocusNode {
            id: "transport.play".to_string(),
            zone: FocusZone::Transport,
            accessible_name: "播放按钮".to_string(),
            value_text: Some("已停止".to_string()),
            bounds: Rect::new(20.0, 20.0, 120.0, 28.0),
            is_text_input: false,
            enabled: true,
            grid_row: 0,
            grid_col: 0,
        },
        FocusNode {
            id: "transport.record".to_string(),
            zone: FocusZone::Transport,
            accessible_name: "录制按钮".to_string(),
            value_text: Some("待机".to_string()),
            bounds: Rect::new(150.0, 20.0, 120.0, 28.0),
            is_text_input: false,
            enabled: true,
            grid_row: 0,
            grid_col: 1,
        },
        FocusNode {
            id: "transport.bpm_input".to_string(),
            zone: FocusZone::Transport,
            accessible_name: "工程速度输入".to_string(),
            value_text: Some(format_bpm_value(project_bpm)),
            bounds: Rect::new(280.0, 20.0, 140.0, 28.0),
            is_text_input: true,
            enabled: true,
            grid_row: 0,
            grid_col: 2,
        },
        FocusNode {
            id: "transport.loop".to_string(),
            zone: FocusZone::Transport,
            accessible_name: "循环区间".to_string(),
            value_text: Some("已开启".to_string()),
            bounds: Rect::new(430.0, 20.0, 120.0, 28.0),
            is_text_input: false,
            enabled: true,
            grid_row: 0,
            grid_col: 3,
        },
        FocusNode {
            id: "track.1.header".to_string(),
            zone: FocusZone::TrackList,
            accessible_name: "轨道 1 主旋律".to_string(),
            value_text: Some("已选中".to_string()),
            bounds: Rect::new(20.0, 90.0, 180.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 0,
            grid_col: 0,
        },
        FocusNode {
            id: "track.2.header".to_string(),
            zone: FocusZone::TrackList,
            accessible_name: "轨道 2 鼓组".to_string(),
            value_text: Some("正常".to_string()),
            bounds: Rect::new(20.0, 130.0, 180.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 1,
            grid_col: 0,
        },
        FocusNode {
            id: "track.3.header".to_string(),
            zone: FocusZone::TrackList,
            accessible_name: "轨道 3 低音贝斯".to_string(),
            value_text: Some("独奏".to_string()),
            bounds: Rect::new(20.0, 170.0, 180.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 2,
            grid_col: 0,
        },
        FocusNode {
            id: "timeline.clip_1".to_string(),
            zone: FocusZone::Timeline,
            accessible_name: "主旋律前奏片段".to_string(),
            value_text: Some("第 1 至 5 小节".to_string()),
            bounds: Rect::new(220.0, 90.0, 320.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 0,
            grid_col: 0,
        },
        FocusNode {
            id: "timeline.clip_2".to_string(),
            zone: FocusZone::Timeline,
            accessible_name: "鼓组律动片段".to_string(),
            value_text: Some("第 1 至 9 小节".to_string()),
            bounds: Rect::new(220.0, 130.0, 320.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 1,
            grid_col: 0,
        },
        FocusNode {
            id: "timeline.snap_toggle".to_string(),
            zone: FocusZone::Timeline,
            accessible_name: "网格吸附".to_string(),
            value_text: Some("十六分音符".to_string()),
            bounds: Rect::new(220.0, 170.0, 320.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 2,
            grid_col: 0,
        },
        FocusNode {
            id: "mixer.track_1.fader".to_string(),
            zone: FocusZone::Mixer,
            accessible_name: "轨道 1 推子".to_string(),
            value_text: Some(format_db_value(track1_fader_db)),
            bounds: Rect::new(20.0, 260.0, 140.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 0,
            grid_col: 0,
        },
        FocusNode {
            id: "mixer.track_1.pan".to_string(),
            zone: FocusZone::Mixer,
            accessible_name: "轨道 1 声像".to_string(),
            value_text: Some(format_pan_value(-0.15)),
            bounds: Rect::new(170.0, 260.0, 140.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 0,
            grid_col: 1,
        },
        FocusNode {
            id: "mixer.master.fader".to_string(),
            zone: FocusZone::Mixer,
            accessible_name: "主输出推子".to_string(),
            value_text: Some(format_db_value(0.0)),
            bounds: Rect::new(320.0, 260.0, 140.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 0,
            grid_col: 2,
        },
        FocusNode {
            id: "drawer.tab_piano_roll".to_string(),
            zone: FocusZone::BottomDrawer,
            accessible_name: "钢琴卷帘标签页".to_string(),
            value_text: Some("已展开".to_string()),
            bounds: Rect::new(490.0, 260.0, 140.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 0,
            grid_col: 0,
        },
        FocusNode {
            id: "drawer.eq.band_gain".to_string(),
            zone: FocusZone::BottomDrawer,
            accessible_name: "均衡频段增益".to_string(),
            value_text: Some(format_db_value(2.4)),
            bounds: Rect::new(640.0, 260.0, 140.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 0,
            grid_col: 1,
        },
        FocusNode {
            id: "drawer.preset.search".to_string(),
            zone: FocusZone::BottomDrawer,
            accessible_name: "预设库搜索框".to_string(),
            value_text: Some("温暖合成器".to_string()),
            bounds: Rect::new(790.0, 260.0, 140.0, 32.0),
            is_text_input: true,
            enabled: true,
            grid_row: 0,
            grid_col: 2,
        },
        FocusNode {
            id: "inspector.track_name".to_string(),
            zone: FocusZone::Inspector,
            accessible_name: "轨道名称输入框".to_string(),
            value_text: Some("主旋律合成器".to_string()),
            bounds: Rect::new(560.0, 90.0, 180.0, 32.0),
            is_text_input: true,
            enabled: true,
            grid_row: 0,
            grid_col: 0,
        },
        FocusNode {
            id: "inspector.synth_cutoff".to_string(),
            zone: FocusZone::Inspector,
            accessible_name: "滤波截止频率".to_string(),
            value_text: Some("2.4 kHz".to_string()),
            bounds: Rect::new(560.0, 130.0, 180.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 1,
            grid_col: 0,
        },
        FocusNode {
            id: "inspector.stereo_width".to_string(),
            zone: FocusZone::Inspector,
            accessible_name: "立体声宽度".to_string(),
            value_text: Some("100%".to_string()),
            bounds: Rect::new(560.0, 170.0, 180.0, 32.0),
            is_text_input: false,
            enabled: true,
            grid_row: 2,
            grid_col: 0,
        },
    ];

    for node in entries {
        let _ = nav.register_node(node);
    }
    nav
}

pub fn build_a11y_keyboard_overlay_view(
    state: &A11yKeyboardState,
    metrics: A11yKeyboardViewportMetrics,
    view: &mut ViewBuilder<'_>,
) {
    let latest_msg = state.live_region.latest().map(|a| a.message.as_str());
    let canvas_cmds = build_a11y_workspace_canvas_commands(
        &state.navigator,
        metrics.canvas_size,
        state.contrast_mode,
        latest_msg,
    );
    let primitive_count = canvas_cmds.len();
    let audit = state.audit();

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(metrics.viewport_width))
        .height(Dim::px(metrics.viewport_height))
        .fill(Token::SURFACE.raw())
        .padding(Edges::ltrb(14.0, 10.0, 14.0, 10.0))
        .gap(8.0);

    view.container(KEY_A11Y_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(12.0, 8.0, 12.0, 8.0))
            .gap(8.0);
        root.container(KEY_A11Y_HEADER, header_desc, |header| {
            header.text(
                ui_key!("daw_m10_a11y_title"),
                COPY_A11Y_TITLE,
                TextStyle::sized(15.0),
            );
            if !metrics.compact {
                header.text(
                    ui_key!("daw_m10_a11y_subtitle"),
                    COPY_A11Y_SUBTITLE,
                    TextStyle::sized(11.5),
                );
            }
            header.badge(
                ui_key!("daw_m10_a11y_contrast_badge"),
                BadgeDesc::label(state.contrast_mode.label()),
            );
            header.badge(
                ui_key!("daw_m10_a11y_trap_badge"),
                BadgeDesc::label(if state.navigator.is_modal_trapped() {
                    COPY_A11Y_STATUS_TRAP_ACTIVE
                } else {
                    COPY_A11Y_STATUS_TRAP_INACTIVE
                }),
            );
            header.badge(
                ui_key!("daw_m10_a11y_shortcut_badge"),
                BadgeDesc::label(if state.is_single_key_transport_suppressed() {
                    COPY_A11Y_STATUS_SHORTCUT_SUPPRESSED
                } else {
                    COPY_A11Y_STATUS_SHORTCUT_ACTIVE
                }),
            );
            header.badge(
                ui_key!("daw_m10_a11y_primitive_badge"),
                BadgeDesc::label(format_primitive_budget_badge(
                    primitive_count,
                    MAX_FOCUS_RING_FRAME_PRIMITIVES,
                )),
            );
        });

        let zone_bar_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_SUNKEN.raw())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(6.0);
        root.container(KEY_A11Y_ZONE_BAR, zone_bar_desc, |bar| {
            for zone in FocusZone::ALL {
                let active =
                    state.navigator.active_zone() == zone && !state.navigator.is_modal_trapped();
                let btn = ButtonDesc::new(Rect::ZERO, zone.label())
                    .with_variant(if active {
                        ButtonVariant::Primary
                    } else {
                        ButtonVariant::Subtle
                    })
                    .compact()
                    .with_accessible_name(format!("跳转至工作区 {}", zone.label()));
                bar.button_action(
                    ui_key!("daw_m10_a11y_zone_btn") ^ (zone.index() as u64 + 1),
                    btn,
                    A11yKeyboardAction::JumpZone(zone),
                );
            }

            let trap_label = if state.navigator.is_modal_trapped() {
                COPY_A11Y_BTN_EXIT_TRAP
            } else {
                COPY_A11Y_BTN_TOGGLE_TRAP
            };
            let trap_btn = ButtonDesc::new(Rect::ZERO, trap_label)
                .with_variant(if state.navigator.is_modal_trapped() {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(trap_label);
            bar.button_action(
                ui_key!("daw_m10_a11y_trap_btn"),
                trap_btn,
                A11yKeyboardAction::ToggleDemoModalTrap,
            );

            let contrast_btn = ButtonDesc::new(Rect::ZERO, COPY_A11Y_BTN_CYCLE_CONTRAST)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_A11Y_BTN_CYCLE_CONTRAST);
            bar.button_action(
                ui_key!("daw_m10_a11y_contrast_btn"),
                contrast_btn,
                A11yKeyboardAction::CycleContrastMode,
            );
        });
        root.declare_semantic(KEY_A11Y_ZONE_BAR, Role::Group, COPY_A11Y_ACC_ZONE_BAR);

        root.canvas_draw_list(KEY_A11Y_CANVAS, Some(metrics.canvas_size), canvas_cmds);
        root.declare_semantic(KEY_A11Y_CANVAS, Role::Canvas, COPY_A11Y_ACC_CANVAS);

        let controls_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .gap(6.0);
        root.container(KEY_A11Y_CONTROLS_BAR, controls_desc, |row| {
            let prev_zone = ButtonDesc::new(Rect::ZERO, COPY_A11Y_BTN_PREV_ZONE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_A11Y_BTN_PREV_ZONE);
            row.button_action(
                ui_key!("daw_m10_a11y_prev_zone"),
                prev_zone,
                A11yKeyboardAction::PreviousZone,
            );

            let next_zone = ButtonDesc::new(Rect::ZERO, COPY_A11Y_BTN_NEXT_ZONE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_A11Y_BTN_NEXT_ZONE);
            row.button_action(
                ui_key!("daw_m10_a11y_next_zone"),
                next_zone,
                A11yKeyboardAction::NextZone,
            );

            let prev_node = ButtonDesc::new(Rect::ZERO, COPY_A11Y_BTN_PREV_NODE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_A11Y_BTN_PREV_NODE);
            row.button_action(
                ui_key!("daw_m10_a11y_prev_node"),
                prev_node,
                A11yKeyboardAction::PreviousNode,
            );

            let next_node = ButtonDesc::new(Rect::ZERO, COPY_A11Y_BTN_NEXT_NODE)
                .with_variant(ButtonVariant::Subtle)
                .compact()
                .with_accessible_name(COPY_A11Y_BTN_NEXT_NODE);
            row.button_action(
                ui_key!("daw_m10_a11y_next_node"),
                next_node,
                A11yKeyboardAction::NextNode,
            );

            row.text(
                ui_key!("daw_m10_a11y_hint_text"),
                format!("{COPY_A11Y_HINT_F6} · {COPY_A11Y_HINT_TAB} · {COPY_A11Y_HINT_ESC}"),
                TextStyle::sized(11.0),
            );
        });

        let live_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(10.0, 6.0, 10.0, 6.0))
            .gap(8.0);
        root.container(KEY_A11Y_LIVE_REGION, live_desc, |live| {
            live.badge(
                ui_key!("daw_m10_a11y_live_heading"),
                BadgeDesc::label(COPY_A11Y_LIVE_REGION_HEADING),
            );
            live.text(
                ui_key!("daw_m10_a11y_live_latest"),
                latest_msg.unwrap_or(COPY_A11Y_LIVE_REGION_EMPTY),
                TextStyle::sized(12.0),
            );
            live.badge(
                ui_key!("daw_m10_a11y_audit_badge"),
                BadgeDesc::label(if audit.passed() {
                    format!("{COPY_A11Y_AUDIT_PASS}（{} 项）", audit.catalog_entries)
                } else {
                    format!("{COPY_A11Y_AUDIT_FAIL}（{} 处）", audit.issues.len())
                }),
            );
            if !metrics.compact {
                live.text(
                    ui_key!("daw_m10_a11y_hint_activate"),
                    COPY_A11Y_HINT_ACTIVATE,
                    TextStyle::sized(11.0),
                );
            }
        });
        root.declare_semantic(KEY_A11Y_LIVE_REGION, Role::Group, COPY_A11Y_ACC_LIVE_REGION);
    });
    view.declare_semantic(KEY_A11Y_ROOT, Role::Group, COPY_A11Y_ACC_ROOT);
}
