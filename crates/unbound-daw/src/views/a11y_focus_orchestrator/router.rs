use crate::views::a11y_focus_orchestrator::graph::FocusGraph;
use crate::views::a11y_focus_orchestrator::live_announce::LiveAnnounceQueue;
use crate::views::a11y_focus_orchestrator::types::{
    FocusKey, FocusKeyEvent, FocusNode, FocusWorkspace, GridDirection, ModalTrapFrame,
    RouteDisposition,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[derive(Debug, Clone, PartialEq)]
pub struct FocusOrchestrator {
    pub graph: FocusGraph,
    pub active_workspace: FocusWorkspace,
    pub focused_id: Option<String>,
    pub trap_stack: Vec<ModalTrapFrame>,
    pub announcements: LiveAnnounceQueue,
    pub theme: DawThemeId,
}

impl Default for FocusOrchestrator {
    fn default() -> Self {
        Self::new(DawThemeId::Dark)
    }
}

impl FocusOrchestrator {
    #[must_use]
    pub fn new(theme: DawThemeId) -> Self {
        let graph = FocusGraph::studio_default();
        let initial_focus = graph.preferred_node_in_workspace(FocusWorkspace::Transport);
        Self {
            graph,
            active_workspace: FocusWorkspace::Transport,
            focused_id: initial_focus,
            trap_stack: Vec::new(),
            announcements: LiveAnnounceQueue::new(),
            theme,
        }
    }

    #[must_use]
    pub fn from_graph(graph: FocusGraph, theme: DawThemeId) -> Self {
        let mut active_workspace = FocusWorkspace::Transport;
        let mut focused_id = None;
        for ws in FocusWorkspace::ALL {
            if let Some(id) = graph.preferred_node_in_workspace(ws) {
                active_workspace = ws;
                focused_id = Some(id);
                break;
            }
        }
        Self {
            graph,
            active_workspace,
            focused_id,
            trap_stack: Vec::new(),
            announcements: LiveAnnounceQueue::new(),
            theme,
        }
    }

    #[must_use]
    pub fn focused_id(&self) -> Option<&str> {
        self.focused_id.as_deref()
    }

    #[must_use]
    pub fn focused_node(&self) -> Option<&FocusNode> {
        self.focused_id
            .as_deref()
            .and_then(|id| self.graph.node_by_id(id))
    }

    #[must_use]
    pub fn is_text_input_focused(&self) -> bool {
        self.focused_node()
            .is_some_and(|node| node.role.is_text_input())
    }

    #[must_use]
    pub fn active_trap(&self) -> Option<&ModalTrapFrame> {
        self.trap_stack.last()
    }

    #[must_use]
    pub fn is_modal_trapped(&self) -> bool {
        !self.trap_stack.is_empty()
    }

    #[must_use]
    pub fn trap_depth(&self) -> usize {
        self.trap_stack.len()
    }

    pub fn set_theme(&mut self, theme: DawThemeId) {
        self.theme = theme;
    }

    pub fn set_workspace_visible(&mut self, workspace: FocusWorkspace, visible: bool) {
        self.graph.set_workspace_visible(workspace, visible);
        if !visible
            && self.trap_stack.is_empty()
            && self.active_workspace == workspace
            && let Some(next_ws) = self.find_next_visible_workspace(workspace, false)
            && let Some(target_id) = self.graph.preferred_node_in_workspace(next_ws)
        {
            let _ = self.focus_node(&target_id);
        }
    }

    pub fn focus_node(&mut self, target_id: &str) -> RouteDisposition {
        let Some(node) = self.graph.node_by_id(target_id) else {
            return RouteDisposition::NoOp;
        };
        if !node.is_focusable() {
            return RouteDisposition::NoOp;
        }
        if let Some(trap) = self.trap_stack.last() {
            if !trap.node_ids.iter().any(|allowed| allowed == target_id) {
                return RouteDisposition::NoOp;
            }
        } else if !self.graph.is_workspace_visible(node.workspace) {
            return RouteDisposition::NoOp;
        }

        let target_ws = node.workspace;
        let target_label = node.label.clone();
        let target_role = node.role;
        let prev_id = self.focused_id.clone();
        let prev_ws = self.active_workspace;

        self.focused_id = Some(target_id.to_string());
        if self.trap_stack.is_empty() {
            self.active_workspace = target_ws;
            self.graph.set_roving_node(target_ws, target_id);
        }

        let workspace_changed = self.trap_stack.is_empty() && prev_ws != target_ws;
        let changed = prev_id.as_deref() != Some(target_id);
        if changed {
            if workspace_changed {
                self.announcements
                    .announce_workspace_jump(target_ws, &target_label, target_role);
            } else {
                self.announcements
                    .announce_focus_move(target_ws, &target_label, target_role);
            }
        }

        RouteDisposition::FocusMoved {
            workspace: target_ws,
            node_id: target_id.to_string(),
            workspace_changed,
        }
    }

    pub fn push_trap(
        &mut self,
        trap_id: impl Into<String>,
        title: impl Into<String>,
        node_ids: Vec<String>,
    ) -> RouteDisposition {
        let valid_ids: Vec<String> = node_ids
            .into_iter()
            .filter(|id| {
                self.graph
                    .node_by_id(id)
                    .is_some_and(FocusNode::is_focusable)
            })
            .collect();
        let Some(first_id) = valid_ids.first().cloned() else {
            return RouteDisposition::NoOp;
        };

        let trap_id_str = trap_id.into();
        let title_str = title.into();
        let frame = ModalTrapFrame {
            trap_id: trap_id_str.clone(),
            title: title_str.clone(),
            node_ids: valid_ids,
            restore_workspace: self.active_workspace,
            restore_node_id: self.focused_id.clone(),
        };
        self.trap_stack.push(frame);
        self.focused_id = Some(first_id.clone());

        let first_label = self
            .graph
            .node_by_id(&first_id)
            .map(|n| n.label.clone())
            .unwrap_or_default();
        self.announcements
            .announce_modal_enter(&title_str, &first_label);

        RouteDisposition::ModalTrapEntered {
            trap_id: trap_id_str,
            focused_node_id: first_id,
        }
    }

    pub fn pop_trap(&mut self) -> RouteDisposition {
        let Some(popped) = self.trap_stack.pop() else {
            return RouteDisposition::NoOp;
        };
        self.active_workspace = popped.restore_workspace;

        let restored_id = popped
            .restore_node_id
            .filter(|id| {
                self.graph
                    .node_by_id(id)
                    .is_some_and(FocusNode::is_focusable)
            })
            .or_else(|| {
                self.graph
                    .preferred_node_in_workspace(popped.restore_workspace)
            });

        self.focused_id = restored_id.clone();
        if self.trap_stack.is_empty()
            && let Some(ref id) = restored_id
        {
            self.graph.set_roving_node(popped.restore_workspace, id);
        }

        let restored_label = restored_id
            .as_deref()
            .and_then(|id| self.graph.node_by_id(id))
            .map(|n| n.label.as_str());
        self.announcements.announce_modal_exit(
            &popped.title,
            popped.restore_workspace,
            restored_label,
        );

        RouteDisposition::ModalTrapExited {
            trap_id: popped.trap_id,
            restored_workspace: popped.restore_workspace,
            restored_node_id: restored_id,
        }
    }

    pub fn handle_key_event(&mut self, event: FocusKeyEvent) -> RouteDisposition {
        match event.key {
            FocusKey::Escape => {
                if self.is_modal_trapped() {
                    self.pop_trap()
                } else {
                    RouteDisposition::PassThroughCommand
                }
            }
            FocusKey::F6 => self.cycle_workspace(event.modifiers.shift),
            FocusKey::Tab => self.cycle_tab(event.modifiers.shift),
            FocusKey::ArrowUp => self.handle_directional(GridDirection::Up, event.modifiers.shift),
            FocusKey::ArrowDown => {
                self.handle_directional(GridDirection::Down, event.modifiers.shift)
            }
            FocusKey::ArrowLeft => {
                self.handle_directional(GridDirection::Left, event.modifiers.shift)
            }
            FocusKey::ArrowRight => {
                self.handle_directional(GridDirection::Right, event.modifiers.shift)
            }
            FocusKey::Home => self.jump_boundary(true),
            FocusKey::End => self.jump_boundary(false),
            FocusKey::Enter => RouteDisposition::PassThroughCommand,
            FocusKey::Space | FocusKey::Character(_) => self.route_character_or_space(event),
        }
    }

    fn route_character_or_space(&mut self, event: FocusKeyEvent) -> RouteDisposition {
        if self.is_text_input_focused() {
            if event.modifiers.has_primary_command() {
                return RouteDisposition::PassThroughCommand;
            }
            if let Some(node) = self.focused_node() {
                let id = node.id.clone();
                let label = node.label.clone();
                self.announcements.announce_text_input_guard(&label);
                return RouteDisposition::SuppressedForTextInput { node_id: id };
            }
        }
        RouteDisposition::PassThroughShortcut
    }

    fn find_next_visible_workspace(
        &self,
        from: FocusWorkspace,
        reverse: bool,
    ) -> Option<FocusWorkspace> {
        let mut candidate = from;
        for _ in 0..FocusWorkspace::ALL.len() {
            candidate = if reverse {
                candidate.previous()
            } else {
                candidate.next()
            };
            if self.graph.preferred_node_in_workspace(candidate).is_some() {
                return Some(candidate);
            }
        }
        None
    }

    fn cycle_workspace(&mut self, reverse: bool) -> RouteDisposition {
        if self.is_modal_trapped() {
            return RouteDisposition::NoOp;
        }
        let Some(next_ws) = self.find_next_visible_workspace(self.active_workspace, reverse) else {
            return RouteDisposition::NoOp;
        };
        let Some(target_id) = self.graph.preferred_node_in_workspace(next_ws) else {
            return RouteDisposition::NoOp;
        };
        self.focus_node(&target_id)
    }

    fn active_sequence_ids(&self) -> Vec<String> {
        if let Some(trap) = self.trap_stack.last() {
            trap.node_ids
                .iter()
                .filter(|id| {
                    self.graph
                        .node_by_id(id)
                        .is_some_and(FocusNode::is_focusable)
                })
                .cloned()
                .collect()
        } else {
            self.graph.tab_order_ids()
        }
    }

    fn cycle_tab(&mut self, reverse: bool) -> RouteDisposition {
        let order = self.active_sequence_ids();
        if order.is_empty() {
            return RouteDisposition::NoOp;
        }
        let current_idx = self
            .focused_id
            .as_deref()
            .and_then(|id| order.iter().position(|item| item == id));
        let next_idx = match current_idx {
            Some(idx) if reverse => {
                if idx == 0 {
                    order.len() - 1
                } else {
                    idx - 1
                }
            }
            Some(idx) => (idx + 1) % order.len(),
            None if reverse => order.len() - 1,
            None => 0,
        };
        let target_id = order[next_idx].clone();
        self.focus_node(&target_id)
    }

    fn handle_directional(&mut self, direction: GridDirection, shift: bool) -> RouteDisposition {
        let Some(current_id) = self.focused_id.clone() else {
            return RouteDisposition::NoOp;
        };

        let should_step_numeric = self.graph.node_by_id(&current_id).is_some_and(|node| {
            node.numeric_step.is_some()
                && (shift
                    || matches!(
                        node.role,
                        crate::views::a11y_focus_orchestrator::types::FocusControlRole::Slider
                    ))
        });

        if should_step_numeric {
            let delta = match direction {
                GridDirection::Up | GridDirection::Right => 1,
                GridDirection::Down | GridDirection::Left => -1,
            };
            if let Some(node) = self.graph.node_by_id_mut(&current_id)
                && let Some(spec) = node.numeric_step.as_mut()
            {
                let _ = spec.step(delta, shift);
                let formatted = spec.formatted_value();
                let label = node.label.clone();
                self.announcements
                    .announce_numeric_step(&label, &formatted, shift);
                return RouteDisposition::NumericAdjusted {
                    node_id: current_id,
                    formatted_value: formatted,
                    fine: shift,
                };
            }
        }

        let trap_ids = self.trap_stack.last().map(|t| t.node_ids.as_slice());
        if let Some(neighbor_id) = self
            .graph
            .find_2d_neighbor(&current_id, direction, trap_ids)
        {
            return self.focus_node(&neighbor_id);
        }

        RouteDisposition::NoOp
    }

    fn jump_boundary(&mut self, to_start: bool) -> RouteDisposition {
        let candidates: Vec<String> = if let Some(trap) = self.trap_stack.last() {
            trap.node_ids
                .iter()
                .filter(|id| {
                    self.graph
                        .node_by_id(id)
                        .is_some_and(FocusNode::is_focusable)
                })
                .cloned()
                .collect()
        } else {
            self.graph
                .focusable_ids_in_workspace(self.active_workspace)
                .into_iter()
                .map(str::to_string)
                .collect()
        };

        let target = if to_start {
            candidates.first()
        } else {
            candidates.last()
        };
        let Some(target_id) = target.cloned() else {
            return RouteDisposition::NoOp;
        };
        self.focus_node(&target_id)
    }
}
