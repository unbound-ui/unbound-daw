use std::collections::BTreeMap;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::a11y_keyboard::copy::{
    COPY_A11Y_CONTRAST_DARK, COPY_A11Y_CONTRAST_HIGH, COPY_A11Y_CONTRAST_LIGHT,
    COPY_A11Y_ZONE_BOTTOM_DRAWER, COPY_A11Y_ZONE_INSPECTOR, COPY_A11Y_ZONE_MIXER,
    COPY_A11Y_ZONE_TIMELINE, COPY_A11Y_ZONE_TRACK_LIST, COPY_A11Y_ZONE_TRANSPORT,
};
use crate::views::studio_theme::palette::Rgba8;

pub const MAX_FOCUS_RING_FRAME_PRIMITIVES: usize = 600;
pub const FOCUS_RING_STROKE_PX: f32 = 2.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum FocusZone {
    #[default]
    Transport,
    TrackList,
    Timeline,
    Mixer,
    BottomDrawer,
    Inspector,
}

impl FocusZone {
    pub const ALL: [Self; 6] = [
        Self::Transport,
        Self::TrackList,
        Self::Timeline,
        Self::Mixer,
        Self::BottomDrawer,
        Self::Inspector,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Transport => 0,
            Self::TrackList => 1,
            Self::Timeline => 2,
            Self::Mixer => 3,
            Self::BottomDrawer => 4,
            Self::Inspector => 5,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Transport => Self::TrackList,
            Self::TrackList => Self::Timeline,
            Self::Timeline => Self::Mixer,
            Self::Mixer => Self::BottomDrawer,
            Self::BottomDrawer => Self::Inspector,
            Self::Inspector => Self::Transport,
        }
    }

    pub const fn previous(self) -> Self {
        match self {
            Self::Transport => Self::Inspector,
            Self::TrackList => Self::Transport,
            Self::Timeline => Self::TrackList,
            Self::Mixer => Self::Timeline,
            Self::BottomDrawer => Self::Mixer,
            Self::Inspector => Self::BottomDrawer,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Transport => COPY_A11Y_ZONE_TRANSPORT,
            Self::TrackList => COPY_A11Y_ZONE_TRACK_LIST,
            Self::Timeline => COPY_A11Y_ZONE_TIMELINE,
            Self::Mixer => COPY_A11Y_ZONE_MIXER,
            Self::BottomDrawer => COPY_A11Y_ZONE_BOTTOM_DRAWER,
            Self::Inspector => COPY_A11Y_ZONE_INSPECTOR,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum A11yContrastMode {
    #[default]
    Dark,
    Light,
    HighContrast,
}

impl A11yContrastMode {
    pub const fn from_theme(theme: ThemeKind) -> Self {
        match theme {
            ThemeKind::Dark => Self::Dark,
            ThemeKind::Light => Self::Light,
            ThemeKind::HighContrast => Self::HighContrast,
        }
    }

    pub const fn theme_kind(self) -> ThemeKind {
        match self {
            Self::Dark => ThemeKind::Dark,
            Self::Light => ThemeKind::Light,
            Self::HighContrast => ThemeKind::HighContrast,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::HighContrast,
            Self::HighContrast => Self::Dark,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Dark => COPY_A11Y_CONTRAST_DARK,
            Self::Light => COPY_A11Y_CONTRAST_LIGHT,
            Self::HighContrast => COPY_A11Y_CONTRAST_HIGH,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusRingPalette {
    pub surface_bg: Rgba8,
    pub zone_bg: Rgba8,
    pub zone_active_bg: Rgba8,
    pub zone_border: Rgba8,
    pub zone_active_border: Rgba8,
    pub node_bg: Rgba8,
    pub node_border: Rgba8,
    pub text_primary: Rgba8,
    pub text_muted: Rgba8,
    pub outer_ring: Rgba8,
    pub inner_ring: Rgba8,
    pub outer_glow: Rgba8,
    pub modal_scrim: Rgba8,
    pub modal_bg: Rgba8,
}

impl FocusRingPalette {
    pub const fn for_mode(mode: A11yContrastMode) -> Self {
        match mode {
            A11yContrastMode::Dark => Self {
                surface_bg: Rgba8::rgb(18, 22, 29),
                zone_bg: Rgba8::rgb(26, 31, 41),
                zone_active_bg: Rgba8::rgb(32, 40, 54),
                zone_border: Rgba8::rgb(63, 73, 92),
                zone_active_border: Rgba8::rgb(96, 165, 250),
                node_bg: Rgba8::rgb(37, 45, 60),
                node_border: Rgba8::rgb(82, 94, 117),
                text_primary: Rgba8::rgb(238, 244, 252),
                text_muted: Rgba8::rgb(162, 175, 196),
                outer_ring: Rgba8::rgb(56, 224, 255),
                inner_ring: Rgba8::rgb(11, 15, 22),
                outer_glow: Rgba8::new(56, 224, 255, 76),
                modal_scrim: Rgba8::new(8, 11, 16, 172),
                modal_bg: Rgba8::rgb(28, 34, 46),
            },
            A11yContrastMode::Light => Self {
                surface_bg: Rgba8::rgb(241, 245, 249),
                zone_bg: Rgba8::rgb(255, 255, 255),
                zone_active_bg: Rgba8::rgb(238, 245, 255),
                zone_border: Rgba8::rgb(186, 198, 214),
                zone_active_border: Rgba8::rgb(29, 78, 216),
                node_bg: Rgba8::rgb(244, 247, 251),
                node_border: Rgba8::rgb(148, 163, 184),
                text_primary: Rgba8::rgb(15, 23, 42),
                text_muted: Rgba8::rgb(71, 85, 105),
                outer_ring: Rgba8::rgb(17, 68, 204),
                inner_ring: Rgba8::rgb(255, 255, 255),
                outer_glow: Rgba8::new(17, 68, 204, 68),
                modal_scrim: Rgba8::new(15, 23, 42, 130),
                modal_bg: Rgba8::rgb(255, 255, 255),
            },
            A11yContrastMode::HighContrast => Self {
                surface_bg: Rgba8::rgb(0, 0, 0),
                zone_bg: Rgba8::rgb(12, 12, 12),
                zone_active_bg: Rgba8::rgb(20, 24, 32),
                zone_border: Rgba8::rgb(210, 210, 210),
                zone_active_border: Rgba8::rgb(255, 230, 0),
                node_bg: Rgba8::rgb(18, 18, 18),
                node_border: Rgba8::rgb(225, 225, 225),
                text_primary: Rgba8::rgb(255, 255, 255),
                text_muted: Rgba8::rgb(224, 224, 224),
                outer_ring: Rgba8::rgb(255, 230, 0),
                inner_ring: Rgba8::rgb(0, 0, 0),
                outer_glow: Rgba8::new(255, 230, 0, 96),
                modal_scrim: Rgba8::new(0, 0, 0, 204),
                modal_bg: Rgba8::rgb(0, 0, 0),
            },
        }
    }
}

const fn to_draw_color(color: Rgba8) -> Draw2dColor {
    Draw2dColor::Rgba([color.r, color.g, color.b, color.a])
}

#[derive(Debug, Clone, PartialEq)]
pub struct FocusNode {
    pub id: String,
    pub zone: FocusZone,
    pub accessible_name: String,
    pub value_text: Option<String>,
    pub bounds: Rect,
    pub is_text_input: bool,
    pub enabled: bool,
    pub grid_row: usize,
    pub grid_col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusTrapFrame {
    pub trap_id: String,
    pub title: String,
    pub node_ids: Vec<String>,
    pub return_focus_id: Option<String>,
    pub return_zone: FocusZone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArrowDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusMoveOutcome {
    pub changed: bool,
    pub zone_changed: bool,
    pub current_zone: FocusZone,
    pub focused_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct FocusRingNavigator {
    nodes: Vec<FocusNode>,
    roving_by_zone: BTreeMap<FocusZone, String>,
    active_zone: FocusZone,
    focused_id: Option<String>,
    trap_stack: Vec<FocusTrapFrame>,
}

impl Default for FocusRingNavigator {
    fn default() -> Self {
        Self::new()
    }
}

impl FocusRingNavigator {
    pub fn new() -> Self {
        Self {
            nodes: Vec::new(),
            roving_by_zone: BTreeMap::new(),
            active_zone: FocusZone::Transport,
            focused_id: None,
            trap_stack: Vec::new(),
        }
    }

    pub fn register_node(&mut self, node: FocusNode) -> bool {
        if node.id.trim().is_empty() || self.nodes.iter().any(|existing| existing.id == node.id) {
            return false;
        }
        let zone = node.zone;
        let id = node.id.clone();
        let enabled = node.enabled;
        self.nodes.push(node);
        if enabled {
            self.roving_by_zone
                .entry(zone)
                .or_insert_with(|| id.clone());
            if self.focused_id.is_none() {
                self.active_zone = zone;
                self.focused_id = Some(id);
            }
        }
        true
    }

    pub fn nodes(&self) -> &[FocusNode] {
        &self.nodes
    }

    pub fn node_by_id(&self, id: &str) -> Option<&FocusNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_by_id_mut(&mut self, id: &str) -> Option<&mut FocusNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub const fn active_zone(&self) -> FocusZone {
        self.active_zone
    }

    pub fn focused_id(&self) -> Option<&str> {
        self.focused_id.as_deref()
    }

    pub fn focused_node(&self) -> Option<&FocusNode> {
        self.focused_id
            .as_deref()
            .and_then(|id| self.node_by_id(id))
    }

    pub fn is_text_input_focused(&self) -> bool {
        self.focused_node().is_some_and(|node| node.is_text_input)
    }

    pub fn active_trap(&self) -> Option<&FocusTrapFrame> {
        self.trap_stack.last()
    }

    pub fn is_modal_trapped(&self) -> bool {
        !self.trap_stack.is_empty()
    }

    pub fn focus_node(&mut self, id: &str) -> FocusMoveOutcome {
        let Some(target) = self.nodes.iter().find(|n| n.id == id && n.enabled) else {
            return FocusMoveOutcome {
                changed: false,
                zone_changed: false,
                current_zone: self.active_zone,
                focused_id: self.focused_id.clone(),
            };
        };
        if let Some(trap) = self.trap_stack.last()
            && !trap.node_ids.iter().any(|allowed| allowed == id)
        {
            return FocusMoveOutcome {
                changed: false,
                zone_changed: false,
                current_zone: self.active_zone,
                focused_id: self.focused_id.clone(),
            };
        }

        let target_zone = target.zone;
        let target_id = target.id.clone();
        let prev_id = self.focused_id.clone();
        let prev_zone = self.active_zone;

        self.active_zone = target_zone;
        self.focused_id = Some(target_id.clone());
        if self.trap_stack.is_empty() {
            self.roving_by_zone.insert(target_zone, target_id.clone());
        }

        FocusMoveOutcome {
            changed: prev_id.as_deref() != Some(target_id.as_str()),
            zone_changed: prev_zone != target_zone,
            current_zone: self.active_zone,
            focused_id: self.focused_id.clone(),
        }
    }

    pub fn cycle_zone(&mut self, reverse: bool) -> FocusMoveOutcome {
        if !self.trap_stack.is_empty() {
            return FocusMoveOutcome {
                changed: false,
                zone_changed: false,
                current_zone: self.active_zone,
                focused_id: self.focused_id.clone(),
            };
        }

        let mut candidate = self.active_zone;
        for _ in 0..FocusZone::ALL.len() {
            candidate = if reverse {
                candidate.previous()
            } else {
                candidate.next()
            };
            if let Some(target_id) = self.preferred_node_in_zone(candidate) {
                return self.focus_node(&target_id);
            }
        }

        FocusMoveOutcome {
            changed: false,
            zone_changed: false,
            current_zone: self.active_zone,
            focused_id: self.focused_id.clone(),
        }
    }

    pub fn jump_to_zone(&mut self, zone: FocusZone) -> FocusMoveOutcome {
        if !self.trap_stack.is_empty() {
            return FocusMoveOutcome {
                changed: false,
                zone_changed: false,
                current_zone: self.active_zone,
                focused_id: self.focused_id.clone(),
            };
        }
        let Some(target_id) = self.preferred_node_in_zone(zone) else {
            return FocusMoveOutcome {
                changed: false,
                zone_changed: false,
                current_zone: self.active_zone,
                focused_id: self.focused_id.clone(),
            };
        };
        self.focus_node(&target_id)
    }

    fn preferred_node_in_zone(&self, zone: FocusZone) -> Option<String> {
        if let Some(saved_id) = self.roving_by_zone.get(&zone)
            && self
                .nodes
                .iter()
                .any(|n| n.id == *saved_id && n.zone == zone && n.enabled)
        {
            return Some(saved_id.clone());
        }
        self.nodes
            .iter()
            .find(|n| n.zone == zone && n.enabled)
            .map(|n| n.id.clone())
    }

    fn ordered_candidate_ids(&self, within_current_zone_only: bool) -> Vec<String> {
        if let Some(trap) = self.trap_stack.last() {
            return trap
                .node_ids
                .iter()
                .filter(|id| self.nodes.iter().any(|n| n.id == **id && n.enabled))
                .cloned()
                .collect();
        }
        if within_current_zone_only {
            return self
                .nodes
                .iter()
                .filter(|n| n.zone == self.active_zone && n.enabled)
                .map(|n| n.id.clone())
                .collect();
        }

        let mut ordered = Vec::with_capacity(self.nodes.len());
        for zone in FocusZone::ALL {
            for node in &self.nodes {
                if node.zone == zone && node.enabled {
                    ordered.push(node.id.clone());
                }
            }
        }
        ordered
    }

    pub fn step_tab(&mut self, reverse: bool) -> FocusMoveOutcome {
        let candidates = self.ordered_candidate_ids(false);
        if candidates.is_empty() {
            return FocusMoveOutcome {
                changed: false,
                zone_changed: false,
                current_zone: self.active_zone,
                focused_id: self.focused_id.clone(),
            };
        }
        let current_idx = self
            .focused_id
            .as_deref()
            .and_then(|id| candidates.iter().position(|c| c == id));
        let next_idx = match current_idx {
            Some(idx) if reverse => {
                if idx == 0 {
                    candidates.len() - 1
                } else {
                    idx - 1
                }
            }
            Some(idx) => (idx + 1) % candidates.len(),
            None if reverse => candidates.len() - 1,
            None => 0,
        };
        let target = candidates[next_idx].clone();
        self.focus_node(&target)
    }

    pub fn step_arrow(&mut self, direction: ArrowDirection) -> FocusMoveOutcome {
        let candidates = self.ordered_candidate_ids(true);
        if candidates.is_empty() {
            return FocusMoveOutcome {
                changed: false,
                zone_changed: false,
                current_zone: self.active_zone,
                focused_id: self.focused_id.clone(),
            };
        }
        let Some(current) = self.focused_node().cloned() else {
            let first = candidates[0].clone();
            return self.focus_node(&first);
        };

        let same_row: Vec<&FocusNode> = candidates
            .iter()
            .filter_map(|id| self.node_by_id(id))
            .filter(|n| n.grid_row == current.grid_row)
            .collect();
        let same_col: Vec<&FocusNode> = candidates
            .iter()
            .filter_map(|id| self.node_by_id(id))
            .filter(|n| n.grid_col == current.grid_col)
            .collect();

        let chosen = match direction {
            ArrowDirection::Left => same_row
                .iter()
                .filter(|n| n.grid_col < current.grid_col)
                .max_by_key(|n| n.grid_col)
                .map(|n| n.id.clone()),
            ArrowDirection::Right => same_row
                .iter()
                .filter(|n| n.grid_col > current.grid_col)
                .min_by_key(|n| n.grid_col)
                .map(|n| n.id.clone()),
            ArrowDirection::Up => same_col
                .iter()
                .filter(|n| n.grid_row < current.grid_row)
                .max_by_key(|n| n.grid_row)
                .map(|n| n.id.clone()),
            ArrowDirection::Down => same_col
                .iter()
                .filter(|n| n.grid_row > current.grid_row)
                .min_by_key(|n| n.grid_row)
                .map(|n| n.id.clone()),
        };

        if let Some(next_id) = chosen {
            return self.focus_node(&next_id);
        }

        let reverse = matches!(direction, ArrowDirection::Left | ArrowDirection::Up);
        let current_idx = candidates
            .iter()
            .position(|id| id == &current.id)
            .unwrap_or(0);
        let next_idx = if reverse {
            if current_idx == 0 {
                candidates.len() - 1
            } else {
                current_idx - 1
            }
        } else {
            (current_idx + 1) % candidates.len()
        };
        let target = candidates[next_idx].clone();
        self.focus_node(&target)
    }

    pub fn jump_boundary(&mut self, to_end: bool) -> FocusMoveOutcome {
        let candidates = self.ordered_candidate_ids(true);
        let target = if to_end {
            candidates.last()
        } else {
            candidates.first()
        };
        let Some(id) = target.cloned() else {
            return FocusMoveOutcome {
                changed: false,
                zone_changed: false,
                current_zone: self.active_zone,
                focused_id: self.focused_id.clone(),
            };
        };
        self.focus_node(&id)
    }

    pub fn push_focus_trap(
        &mut self,
        trap_id: impl Into<String>,
        title: impl Into<String>,
        modal_nodes: Vec<FocusNode>,
    ) -> FocusMoveOutcome {
        let mut allowed_ids = Vec::with_capacity(modal_nodes.len());
        for node in modal_nodes {
            let id = node.id.clone();
            if self.node_by_id(&id).is_none() {
                self.nodes.push(node);
            }
            allowed_ids.push(id);
        }
        if allowed_ids.is_empty() {
            return FocusMoveOutcome {
                changed: false,
                zone_changed: false,
                current_zone: self.active_zone,
                focused_id: self.focused_id.clone(),
            };
        }

        let frame = FocusTrapFrame {
            trap_id: trap_id.into(),
            title: title.into(),
            node_ids: allowed_ids.clone(),
            return_focus_id: self.focused_id.clone(),
            return_zone: self.active_zone,
        };
        self.trap_stack.push(frame);
        self.focus_node(&allowed_ids[0])
    }

    pub fn pop_focus_trap(&mut self) -> Option<(FocusTrapFrame, FocusMoveOutcome)> {
        let frame = self.trap_stack.pop()?;
        self.nodes
            .retain(|node| !frame.node_ids.iter().any(|id| id == &node.id));

        let outcome = if let Some(prev_id) = &frame.return_focus_id {
            self.focus_node(prev_id)
        } else {
            self.jump_to_zone(frame.return_zone)
        };
        Some((frame, outcome))
    }

    pub fn reachable_node_ids(&self) -> Vec<String> {
        self.ordered_candidate_ids(false)
    }
}

pub fn build_focus_ring_draw_commands(
    target_rect: Rect,
    mode: A11yContrastMode,
    corner_radius: f32,
) -> Vec<Draw2dCommand> {
    let palette = FocusRingPalette::for_mode(mode);
    let r = corner_radius.clamp(2.0, 12.0);
    let outer_pad = FOCUS_RING_STROKE_PX;
    let glow_pad = FOCUS_RING_STROKE_PX * 2.0;

    let glow_rect = Rect::new(
        (target_rect.origin.x - glow_pad).max(1.0),
        (target_rect.origin.y - glow_pad).max(1.0),
        target_rect.size.x + glow_pad * 2.0,
        target_rect.size.y + glow_pad * 2.0,
    );
    let outer_rect = Rect::new(
        (target_rect.origin.x - outer_pad).max(1.0),
        (target_rect.origin.y - outer_pad).max(1.0),
        target_rect.size.x + outer_pad * 2.0,
        target_rect.size.y + outer_pad * 2.0,
    );
    let inner_rect = Rect::new(
        target_rect.origin.x,
        target_rect.origin.y,
        target_rect.size.x.max(4.0),
        target_rect.size.y.max(4.0),
    );

    vec![
        Draw2dCommand::RoundedRect {
            rect: glow_rect,
            radii: [r + 3.0; 4],
            fill: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke: to_draw_color(palette.outer_glow),
            stroke_width: 2.0,
            opacity: 1.0,
        },
        Draw2dCommand::RoundedRect {
            rect: outer_rect,
            radii: [r + 2.0; 4],
            fill: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke: to_draw_color(palette.outer_ring),
            stroke_width: FOCUS_RING_STROKE_PX,
            opacity: 1.0,
        },
        Draw2dCommand::RoundedRect {
            rect: inner_rect,
            radii: [r; 4],
            fill: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke: to_draw_color(palette.inner_ring),
            stroke_width: FOCUS_RING_STROKE_PX,
            opacity: 1.0,
        },
    ]
}

pub fn build_a11y_workspace_canvas_commands(
    navigator: &FocusRingNavigator,
    canvas_size: Vec2,
    mode: A11yContrastMode,
    latest_announcement: Option<&str>,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(360.0);
    let h = canvas_size.y.max(240.0);
    let palette = FocusRingPalette::for_mode(mode);

    let mut cmds = Vec::with_capacity(192);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: to_draw_color(palette.surface_bg),
        stroke: to_draw_color(palette.zone_border),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let pad = 12.0;
    let gap = 8.0;
    let transport_h = 54.0;
    let bottom_h = (h * 0.25).clamp(72.0, 128.0);
    let mid_y = pad + transport_h + gap;
    let mid_h = (h - pad * 2.0 - transport_h - bottom_h - gap * 2.0).max(96.0);
    let left_w = (w * 0.22).clamp(132.0, 210.0);
    let right_w = (w * 0.22).clamp(132.0, 216.0);
    let center_w = (w - pad * 2.0 - left_w - right_w - gap * 2.0).max(160.0);
    let mixer_w = (w - pad * 2.0 - gap) * 0.54;
    let drawer_w = w - pad * 2.0 - gap - mixer_w;

    let zone_rects = [
        (
            FocusZone::Transport,
            Rect::new(pad, pad, w - pad * 2.0, transport_h),
        ),
        (FocusZone::TrackList, Rect::new(pad, mid_y, left_w, mid_h)),
        (
            FocusZone::Timeline,
            Rect::new(pad + left_w + gap, mid_y, center_w, mid_h),
        ),
        (
            FocusZone::Inspector,
            Rect::new(pad + left_w + gap + center_w + gap, mid_y, right_w, mid_h),
        ),
        (
            FocusZone::Mixer,
            Rect::new(pad, mid_y + mid_h + gap, mixer_w, bottom_h),
        ),
        (
            FocusZone::BottomDrawer,
            Rect::new(pad + mixer_w + gap, mid_y + mid_h + gap, drawer_w, bottom_h),
        ),
    ];

    let active_zone = navigator.active_zone();
    let focused_id = navigator.focused_id();

    for (zone, rect) in zone_rects {
        let is_active = zone == active_zone && !navigator.is_modal_trapped();
        cmds.push(Draw2dCommand::RoundedRect {
            rect,
            radii: [6.0; 4],
            fill: to_draw_color(if is_active {
                palette.zone_active_bg
            } else {
                palette.zone_bg
            }),
            stroke: to_draw_color(if is_active {
                palette.zone_active_border
            } else {
                palette.zone_border
            }),
            stroke_width: if is_active { 1.5 } else { 1.0 },
            opacity: 1.0,
        });

        cmds.push(Draw2dCommand::text(
            Rect::new(
                rect.origin.x + 10.0,
                rect.origin.y + 6.0,
                (rect.size.x - 20.0).max(40.0),
                18.0,
            ),
            zone.label(),
            12.0,
            to_draw_color(if is_active {
                palette.outer_ring
            } else {
                palette.text_primary
            }),
        ));

        let zone_nodes: Vec<&FocusNode> = navigator
            .nodes()
            .iter()
            .filter(|n| n.zone == zone && n.enabled)
            .filter(|n| {
                navigator
                    .active_trap()
                    .is_none_or(|trap| !trap.node_ids.iter().any(|id| id == &n.id))
            })
            .take(4)
            .collect();

        let inner_x = rect.origin.x + 10.0;
        let inner_y = rect.origin.y + 28.0;
        let inner_w = (rect.size.x - 20.0).max(40.0);
        let inner_h = (rect.size.y - 36.0).max(20.0);
        let horizontal = matches!(
            zone,
            FocusZone::Transport | FocusZone::Mixer | FocusZone::BottomDrawer
        );

        let count = zone_nodes.len().max(1);
        for (idx, node) in zone_nodes.iter().enumerate() {
            let item_rect = if horizontal {
                let item_gap = 6.0;
                let item_w = ((inner_w - item_gap * (count.saturating_sub(1) as f32))
                    / (count as f32))
                    .max(44.0);
                let item_h = inner_h.clamp(20.0, 34.0);
                Rect::new(
                    inner_x + idx as f32 * (item_w + item_gap),
                    inner_y,
                    item_w,
                    item_h,
                )
            } else {
                let item_gap = 6.0;
                let item_h = ((inner_h - item_gap * (count.saturating_sub(1) as f32))
                    / (count as f32))
                    .clamp(22.0, 36.0);
                Rect::new(
                    inner_x,
                    inner_y + idx as f32 * (item_h + item_gap),
                    inner_w,
                    item_h,
                )
            };

            let is_focused = focused_id == Some(node.id.as_str()) && !navigator.is_modal_trapped();
            cmds.push(Draw2dCommand::RoundedRect {
                rect: item_rect,
                radii: [4.0; 4],
                fill: to_draw_color(palette.node_bg),
                stroke: to_draw_color(palette.node_border),
                stroke_width: 1.0,
                opacity: 1.0,
            });

            let label_text = if let Some(val) = &node.value_text {
                format!("{} · {val}", node.accessible_name)
            } else {
                node.accessible_name.clone()
            };
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    item_rect.origin.x + 8.0,
                    item_rect.origin.y + 4.0,
                    (item_rect.size.x - 16.0).max(24.0),
                    (item_rect.size.y - 8.0).max(14.0),
                ),
                label_text,
                11.0,
                to_draw_color(palette.text_primary),
            ));

            if is_focused {
                cmds.extend(build_focus_ring_draw_commands(item_rect, mode, 4.0));
            }
        }
    }

    if let Some(trap) = navigator.active_trap() {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(0.0, 0.0, w, h),
            fill: to_draw_color(palette.modal_scrim),
            stroke: Draw2dColor::Rgba([0, 0, 0, 0]),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let modal_w = (w * 0.44).clamp(280.0, 440.0);
        let modal_h = 168.0;
        let modal_rect = Rect::new((w - modal_w) * 0.5, (h - modal_h) * 0.5, modal_w, modal_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: modal_rect,
            radii: [8.0; 4],
            fill: to_draw_color(palette.modal_bg),
            stroke: to_draw_color(palette.zone_active_border),
            stroke_width: 1.5,
            opacity: 1.0,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                modal_rect.origin.x + 16.0,
                modal_rect.origin.y + 12.0,
                (modal_rect.size.x - 32.0).max(80.0),
                20.0,
            ),
            trap.title.clone(),
            13.0,
            to_draw_color(palette.text_primary),
        ));

        for (idx, node_id) in trap.node_ids.iter().take(3).enumerate() {
            let Some(node) = navigator.node_by_id(node_id) else {
                continue;
            };
            let btn_rect = Rect::new(
                modal_rect.origin.x + 16.0,
                modal_rect.origin.y + 44.0 + idx as f32 * 38.0,
                modal_rect.size.x - 32.0,
                30.0,
            );
            cmds.push(Draw2dCommand::RoundedRect {
                rect: btn_rect,
                radii: [5.0; 4],
                fill: to_draw_color(palette.node_bg),
                stroke: to_draw_color(palette.node_border),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    btn_rect.origin.x + 10.0,
                    btn_rect.origin.y + 6.0,
                    (btn_rect.size.x - 20.0).max(60.0),
                    18.0,
                ),
                node.accessible_name.clone(),
                11.5,
                to_draw_color(palette.text_primary),
            ));
            if focused_id == Some(node.id.as_str()) {
                cmds.extend(build_focus_ring_draw_commands(btn_rect, mode, 5.0));
            }
        }
    }

    if let Some(msg) = latest_announcement {
        let banner_h = 26.0;
        let banner_rect = Rect::new(pad, h - banner_h - 6.0, w - pad * 2.0, banner_h);
        cmds.push(Draw2dCommand::RoundedRect {
            rect: banner_rect,
            radii: [4.0; 4],
            fill: to_draw_color(palette.zone_active_bg),
            stroke: to_draw_color(palette.outer_ring),
            stroke_width: 1.0,
            opacity: 0.96,
        });
        cmds.push(Draw2dCommand::text(
            Rect::new(
                banner_rect.origin.x + 10.0,
                banner_rect.origin.y + 4.0,
                (banner_rect.size.x - 20.0).max(80.0),
                18.0,
            ),
            msg,
            11.0,
            to_draw_color(palette.text_primary),
        ));
    }

    cmds
}
