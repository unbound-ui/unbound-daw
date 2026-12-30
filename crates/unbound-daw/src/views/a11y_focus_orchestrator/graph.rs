use std::collections::{BTreeMap, BTreeSet};

use unbound_ui::math::Rect;

use crate::views::a11y_focus_orchestrator::copy::{
    COPY_CTRL_BPM_INPUT, COPY_CTRL_BROWSER_DRUMS, COPY_CTRL_BROWSER_SEARCH,
    COPY_CTRL_BROWSER_SYNTH, COPY_CTRL_DRAWER_ARRANGE, COPY_CTRL_DRAWER_MASTER,
    COPY_CTRL_DRAWER_MIX, COPY_CTRL_DRAWER_SOUND, COPY_CTRL_INSPECTOR_BYPASS,
    COPY_CTRL_INSPECTOR_GAIN, COPY_CTRL_INSPECTOR_NAME, COPY_CTRL_INSPECTOR_PAN, COPY_CTRL_LOOP,
    COPY_CTRL_MIXER_CH1_FADER, COPY_CTRL_MIXER_CH1_PAN, COPY_CTRL_MIXER_MASTER_FADER,
    COPY_CTRL_MIXER_MONITOR, COPY_CTRL_PIANO_NOTE1, COPY_CTRL_PIANO_NOTE2,
    COPY_CTRL_PIANO_QUANTIZE, COPY_CTRL_PIANO_VELOCITY, COPY_CTRL_PLAY_PAUSE, COPY_CTRL_RECORD,
    COPY_CTRL_STOP, COPY_CTRL_TIMELINE_CLIP1, COPY_CTRL_TIMELINE_CLIP2,
    COPY_CTRL_TIMELINE_LOOP_RANGE, COPY_CTRL_TIMELINE_PLAYHEAD, COPY_CTRL_TRACK1_MUTE,
    COPY_CTRL_TRACK1_SOLO, COPY_CTRL_TRACK2_MUTE, COPY_CTRL_TRACK2_SOLO,
};
use crate::views::a11y_focus_orchestrator::types::{
    FocusControlRole, FocusNode, FocusWorkspace, GridCoord, GridDirection, NumericStepSpec,
};

#[derive(Debug, Clone, PartialEq)]
pub struct FocusGraph {
    nodes: Vec<FocusNode>,
    workspace_visibility: BTreeMap<FocusWorkspace, bool>,
    roving_by_workspace: BTreeMap<FocusWorkspace, String>,
}

impl Default for FocusGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl FocusGraph {
    #[must_use]
    pub fn new() -> Self {
        let mut workspace_visibility = BTreeMap::new();
        for ws in FocusWorkspace::ALL {
            workspace_visibility.insert(ws, true);
        }
        Self {
            nodes: Vec::new(),
            workspace_visibility,
            roving_by_workspace: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn studio_default() -> Self {
        let mut graph = Self::new();
        let default_rect = Rect::new(0.0, 0.0, 120.0, 28.0);

        let _ = graph.register_node(FocusNode::new(
            "transport.play",
            FocusWorkspace::Transport,
            COPY_CTRL_PLAY_PAUSE,
            FocusControlRole::Toggle,
            GridCoord::new(0, 0),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "transport.stop",
            FocusWorkspace::Transport,
            COPY_CTRL_STOP,
            FocusControlRole::Button,
            GridCoord::new(0, 1),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "transport.loop",
            FocusWorkspace::Transport,
            COPY_CTRL_LOOP,
            FocusControlRole::Toggle,
            GridCoord::new(0, 2),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "transport.record",
            FocusWorkspace::Transport,
            COPY_CTRL_RECORD,
            FocusControlRole::Toggle,
            GridCoord::new(0, 3),
            default_rect,
        ));
        let _ = graph.register_node(
            FocusNode::new(
                "transport.bpm",
                FocusWorkspace::Transport,
                COPY_CTRL_BPM_INPUT,
                FocusControlRole::TextInput,
                GridCoord::new(0, 4),
                default_rect,
            )
            .with_numeric_step(NumericStepSpec::new(120.0, 40.0, 300.0, 1.0, 0.1, "拍/分")),
        );

        let _ = graph.register_node(FocusNode::new(
            "browser.search",
            FocusWorkspace::Browser,
            COPY_CTRL_BROWSER_SEARCH,
            FocusControlRole::TextInput,
            GridCoord::new(0, 0),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "browser.synth",
            FocusWorkspace::Browser,
            COPY_CTRL_BROWSER_SYNTH,
            FocusControlRole::ListItem,
            GridCoord::new(1, 0),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "browser.drums",
            FocusWorkspace::Browser,
            COPY_CTRL_BROWSER_DRUMS,
            FocusControlRole::ListItem,
            GridCoord::new(2, 0),
            default_rect,
        ));

        let _ = graph.register_node(FocusNode::new(
            "track_list.t1_mute",
            FocusWorkspace::TrackList,
            COPY_CTRL_TRACK1_MUTE,
            FocusControlRole::Toggle,
            GridCoord::new(0, 0),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "track_list.t1_solo",
            FocusWorkspace::TrackList,
            COPY_CTRL_TRACK1_SOLO,
            FocusControlRole::Toggle,
            GridCoord::new(0, 1),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "track_list.t2_mute",
            FocusWorkspace::TrackList,
            COPY_CTRL_TRACK2_MUTE,
            FocusControlRole::Toggle,
            GridCoord::new(1, 0),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "track_list.t2_solo",
            FocusWorkspace::TrackList,
            COPY_CTRL_TRACK2_SOLO,
            FocusControlRole::Toggle,
            GridCoord::new(1, 1),
            default_rect,
        ));

        let _ = graph.register_node(FocusNode::new(
            "timeline.clip1",
            FocusWorkspace::Timeline,
            COPY_CTRL_TIMELINE_CLIP1,
            FocusControlRole::GridCell,
            GridCoord::new(0, 0),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "timeline.clip2",
            FocusWorkspace::Timeline,
            COPY_CTRL_TIMELINE_CLIP2,
            FocusControlRole::GridCell,
            GridCoord::new(0, 1),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "timeline.loop_range",
            FocusWorkspace::Timeline,
            COPY_CTRL_TIMELINE_LOOP_RANGE,
            FocusControlRole::Slider,
            GridCoord::new(1, 0),
            default_rect,
        ));
        let _ = graph.register_node(
            FocusNode::new(
                "timeline.playhead",
                FocusWorkspace::Timeline,
                COPY_CTRL_TIMELINE_PLAYHEAD,
                FocusControlRole::Slider,
                GridCoord::new(1, 1),
                default_rect,
            )
            .with_numeric_step(NumericStepSpec::new(1.0, 1.0, 128.0, 1.0, 0.25, "小节")),
        );

        let _ = graph.register_node(FocusNode::new(
            "piano_roll.note1",
            FocusWorkspace::PianoRoll,
            COPY_CTRL_PIANO_NOTE1,
            FocusControlRole::GridCell,
            GridCoord::new(0, 0),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "piano_roll.note2",
            FocusWorkspace::PianoRoll,
            COPY_CTRL_PIANO_NOTE2,
            FocusControlRole::GridCell,
            GridCoord::new(0, 1),
            default_rect,
        ));
        let _ = graph.register_node(
            FocusNode::new(
                "piano_roll.velocity",
                FocusWorkspace::PianoRoll,
                COPY_CTRL_PIANO_VELOCITY,
                FocusControlRole::Slider,
                GridCoord::new(1, 0),
                default_rect,
            )
            .with_numeric_step(NumericStepSpec::new(96.0, 1.0, 127.0, 8.0, 1.0, "级")),
        );
        let _ = graph.register_node(FocusNode::new(
            "piano_roll.quantize",
            FocusWorkspace::PianoRoll,
            COPY_CTRL_PIANO_QUANTIZE,
            FocusControlRole::Toggle,
            GridCoord::new(1, 1),
            default_rect,
        ));

        let _ = graph.register_node(
            FocusNode::new(
                "mixer.ch1_fader",
                FocusWorkspace::Mixer,
                COPY_CTRL_MIXER_CH1_FADER,
                FocusControlRole::Slider,
                GridCoord::new(0, 0),
                default_rect,
            )
            .with_numeric_step(NumericStepSpec::new(-6.0, -60.0, 12.0, 1.0, 0.1, "分贝")),
        );
        let _ = graph.register_node(
            FocusNode::new(
                "mixer.ch1_pan",
                FocusWorkspace::Mixer,
                COPY_CTRL_MIXER_CH1_PAN,
                FocusControlRole::Slider,
                GridCoord::new(0, 1),
                default_rect,
            )
            .with_numeric_step(NumericStepSpec::new(0.0, -100.0, 100.0, 5.0, 1.0, "%")),
        );
        let _ = graph.register_node(
            FocusNode::new(
                "mixer.master_fader",
                FocusWorkspace::Mixer,
                COPY_CTRL_MIXER_MASTER_FADER,
                FocusControlRole::Slider,
                GridCoord::new(1, 0),
                default_rect,
            )
            .with_numeric_step(NumericStepSpec::new(0.0, -60.0, 6.0, 1.0, 0.1, "分贝")),
        );
        let _ = graph.register_node(FocusNode::new(
            "mixer.monitor",
            FocusWorkspace::Mixer,
            COPY_CTRL_MIXER_MONITOR,
            FocusControlRole::Toggle,
            GridCoord::new(1, 1),
            default_rect,
        ));

        let _ = graph.register_node(FocusNode::new(
            "bottom_drawer.arrange",
            FocusWorkspace::BottomDrawer,
            COPY_CTRL_DRAWER_ARRANGE,
            FocusControlRole::Tab,
            GridCoord::new(0, 0),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "bottom_drawer.mix",
            FocusWorkspace::BottomDrawer,
            COPY_CTRL_DRAWER_MIX,
            FocusControlRole::Tab,
            GridCoord::new(0, 1),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "bottom_drawer.sound",
            FocusWorkspace::BottomDrawer,
            COPY_CTRL_DRAWER_SOUND,
            FocusControlRole::Tab,
            GridCoord::new(0, 2),
            default_rect,
        ));
        let _ = graph.register_node(FocusNode::new(
            "bottom_drawer.master",
            FocusWorkspace::BottomDrawer,
            COPY_CTRL_DRAWER_MASTER,
            FocusControlRole::Tab,
            GridCoord::new(0, 3),
            default_rect,
        ));

        let _ = graph.register_node(FocusNode::new(
            "inspector.name",
            FocusWorkspace::Inspector,
            COPY_CTRL_INSPECTOR_NAME,
            FocusControlRole::TextInput,
            GridCoord::new(0, 0),
            default_rect,
        ));
        let _ = graph.register_node(
            FocusNode::new(
                "inspector.gain",
                FocusWorkspace::Inspector,
                COPY_CTRL_INSPECTOR_GAIN,
                FocusControlRole::Slider,
                GridCoord::new(1, 0),
                default_rect,
            )
            .with_numeric_step(NumericStepSpec::new(0.0, -24.0, 24.0, 1.0, 0.1, "分贝")),
        );
        let _ = graph.register_node(
            FocusNode::new(
                "inspector.pan",
                FocusWorkspace::Inspector,
                COPY_CTRL_INSPECTOR_PAN,
                FocusControlRole::Slider,
                GridCoord::new(2, 0),
                default_rect,
            )
            .with_numeric_step(NumericStepSpec::new(0.0, -100.0, 100.0, 5.0, 1.0, "%")),
        );
        let _ = graph.register_node(FocusNode::new(
            "inspector.bypass",
            FocusWorkspace::Inspector,
            COPY_CTRL_INSPECTOR_BYPASS,
            FocusControlRole::Toggle,
            GridCoord::new(3, 0),
            default_rect,
        ));

        graph
    }

    pub fn register_node(&mut self, node: FocusNode) -> bool {
        if node.id.trim().is_empty() || self.nodes.iter().any(|n| n.id == node.id) {
            return false;
        }
        let ws = node.workspace;
        let id = node.id.clone();
        let focusable = node.is_focusable();
        self.nodes.push(node);
        if focusable {
            self.roving_by_workspace.entry(ws).or_insert(id);
        }
        true
    }

    pub fn set_workspace_visible(&mut self, workspace: FocusWorkspace, visible: bool) {
        self.workspace_visibility.insert(workspace, visible);
    }

    #[must_use]
    pub fn is_workspace_visible(&self, workspace: FocusWorkspace) -> bool {
        self.workspace_visibility
            .get(&workspace)
            .copied()
            .unwrap_or(true)
    }

    #[must_use]
    pub fn nodes(&self) -> &[FocusNode] {
        &self.nodes
    }

    #[must_use]
    pub fn node_by_id(&self, id: &str) -> Option<&FocusNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_by_id_mut(&mut self, id: &str) -> Option<&mut FocusNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    #[must_use]
    pub fn is_node_reachable(&self, node: &FocusNode) -> bool {
        node.is_focusable() && self.is_workspace_visible(node.workspace)
    }

    pub fn set_roving_node(&mut self, workspace: FocusWorkspace, node_id: impl Into<String>) {
        self.roving_by_workspace.insert(workspace, node_id.into());
    }

    #[must_use]
    pub fn roving_node(&self, workspace: FocusWorkspace) -> Option<&str> {
        self.roving_by_workspace.get(&workspace).map(String::as_str)
    }

    #[must_use]
    pub fn workspace_nodes(&self, workspace: FocusWorkspace) -> Vec<&FocusNode> {
        self.nodes
            .iter()
            .filter(|n| n.workspace == workspace)
            .collect()
    }

    #[must_use]
    pub fn focusable_ids_in_workspace(&self, workspace: FocusWorkspace) -> Vec<&str> {
        if !self.is_workspace_visible(workspace) {
            return Vec::new();
        }
        self.nodes
            .iter()
            .filter(|n| n.workspace == workspace && n.is_focusable())
            .map(|n| n.id.as_str())
            .collect()
    }

    #[must_use]
    pub fn preferred_node_in_workspace(&self, workspace: FocusWorkspace) -> Option<String> {
        if !self.is_workspace_visible(workspace) {
            return None;
        }
        if let Some(roving_id) = self.roving_by_workspace.get(&workspace)
            && let Some(node) = self.node_by_id(roving_id)
            && node.workspace == workspace
            && node.is_focusable()
        {
            return Some(node.id.clone());
        }
        self.nodes
            .iter()
            .find(|n| n.workspace == workspace && n.is_focusable())
            .map(|n| n.id.clone())
    }

    #[must_use]
    pub fn tab_order_ids(&self) -> Vec<String> {
        let mut order = Vec::new();
        for ws in FocusWorkspace::ALL {
            if !self.is_workspace_visible(ws) {
                continue;
            }
            for node in self
                .nodes
                .iter()
                .filter(|n| n.workspace == ws && n.is_focusable())
            {
                order.push(node.id.clone());
            }
        }
        order
    }

    #[must_use]
    pub fn covered_workspaces(&self) -> BTreeSet<FocusWorkspace> {
        let mut covered = BTreeSet::new();
        for node in &self.nodes {
            if node.is_focusable() {
                covered.insert(node.workspace);
            }
        }
        covered
    }

    #[must_use]
    pub fn find_2d_neighbor(
        &self,
        current_id: &str,
        direction: GridDirection,
        allowed_ids: Option<&[String]>,
    ) -> Option<String> {
        let current = self.node_by_id(current_id)?;
        let cur_row = i32::from(current.grid_pos.row);
        let cur_col = i32::from(current.grid_pos.col);

        let mut best: Option<(i32, i32, &str)> = None;
        for candidate in &self.nodes {
            if candidate.id == current.id || !candidate.is_focusable() {
                continue;
            }
            if let Some(allowed) = allowed_ids {
                if !allowed.iter().any(|id| id == &candidate.id) {
                    continue;
                }
            } else if candidate.workspace != current.workspace
                || !self.is_workspace_visible(candidate.workspace)
            {
                continue;
            }

            let d_row = i32::from(candidate.grid_pos.row) - cur_row;
            let d_col = i32::from(candidate.grid_pos.col) - cur_col;

            let (primary, secondary) = match direction {
                GridDirection::Up if d_row < 0 => (-d_row, d_col.abs()),
                GridDirection::Down if d_row > 0 => (d_row, d_col.abs()),
                GridDirection::Left if d_col < 0 => (-d_col, d_row.abs()),
                GridDirection::Right if d_col > 0 => (d_col, d_row.abs()),
                _ => continue,
            };

            let score = (secondary * 4 + primary, primary);
            match best {
                None => best = Some((score.0, score.1, candidate.id.as_str())),
                Some((best_s0, best_s1, _))
                    if score.0 < best_s0 || (score.0 == best_s0 && score.1 < best_s1) =>
                {
                    best = Some((score.0, score.1, candidate.id.as_str()));
                }
                _ => {}
            }
        }

        best.map(|(_, _, id)| id.to_string())
    }
}
