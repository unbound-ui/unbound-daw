use std::collections::BTreeMap;

use unbound_daw_core::bus_matrix_routing_model::{
    BusKind, BusMatrixError, BusMatrixRoutingGraph, BusNode, BusNodeId, ExecutionPlan, MAX_PAN,
    MAX_SEND_GAIN_DB, MIN_PAN, MIN_SEND_GAIN_DB, RoutingEdge, RoutingEdgeId, RoutingTapPoint,
};

use crate::views::bus_matrix_routing_ui::copy::{
    COPY_ERROR_CYCLE_PREFIX, COPY_ERROR_EDGE_MISSING, COPY_ERROR_MASTER_OUT,
    COPY_ERROR_NODE_MISSING, COPY_NODE_BASS, COPY_NODE_DRUMS, COPY_NODE_GUITAR,
    COPY_NODE_MASTER_OUT, COPY_NODE_PLATE_REVERB, COPY_NODE_RHYTHM_GROUP, COPY_NODE_SIDECHAIN_BUS,
    COPY_NODE_VOCAL, COPY_NODE_VOCAL_GROUP, COPY_STATUS_EDGE_ADDED, COPY_STATUS_EDGE_TOGGLED_OFF,
    COPY_STATUS_EDGE_TOGGLED_ON, COPY_STATUS_FILTER_UPDATED, COPY_STATUS_GAIN_UPDATED,
    COPY_STATUS_MUTE_UPDATED, COPY_STATUS_PAN_UPDATED, COPY_STATUS_PHASE_INVERTED,
    COPY_STATUS_PHASE_NORMAL, COPY_STATUS_READY, COPY_STATUS_RESET, COPY_STATUS_SELECTION_CLEARED,
    COPY_STATUS_SOLO_SAFE_UPDATED, COPY_STATUS_SOLO_UPDATED, COPY_STATUS_TAP_CYCLED,
    COPY_STATUS_THEME_SWITCHED,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const BUS_MATRIX_MAX_PRIMITIVES: usize = 1150;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
pub const DEFAULT_GAIN_STEP_DB: f64 = 1.5;
pub const DEFAULT_PAN_STEP: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum BusMatrixFilterKind {
    #[default]
    All,
    Kind(BusKind),
}

impl BusMatrixFilterKind {
    pub const ALL_OPTIONS: [Self; 6] = [
        Self::All,
        Self::Kind(BusKind::Track),
        Self::Kind(BusKind::SubGroup),
        Self::Kind(BusKind::AuxFx),
        Self::Kind(BusKind::Sidechain),
        Self::Kind(BusKind::Master),
    ];

    pub const fn matches(self, kind: BusKind) -> bool {
        match self {
            Self::All => true,
            Self::Kind(expected) => expected as u8 == kind as u8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum BusMatrixTapFilter {
    #[default]
    All,
    Tap(RoutingTapPoint),
}

impl BusMatrixTapFilter {
    pub const ALL_OPTIONS: [Self; 4] = [
        Self::All,
        Self::Tap(RoutingTapPoint::PreFader),
        Self::Tap(RoutingTapPoint::PostFader),
        Self::Tap(RoutingTapPoint::PostFx),
    ];

    pub const fn matches(self, tap: RoutingTapPoint) -> bool {
        match self {
            Self::All => true,
            Self::Tap(expected) => expected as u8 == tap as u8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MatrixCellCoord {
    pub source: BusNodeId,
    pub target: BusNodeId,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BusMatrixUiAction {
    SelectTheme(DawThemeId),
    SetFilterKind(BusMatrixFilterKind),
    SetTapFilter(BusMatrixTapFilter),
    SelectCell {
        source: BusNodeId,
        target: BusNodeId,
    },
    HoverCell(Option<MatrixCellCoord>),
    ToggleEdge {
        source: BusNodeId,
        target: BusNodeId,
    },
    CycleTapPoint {
        source: BusNodeId,
        target: BusNodeId,
    },
    AdjustGainDb {
        edge_id: RoutingEdgeId,
        delta_db: f64,
    },
    AdjustPan {
        edge_id: RoutingEdgeId,
        delta_pan: f64,
    },
    TogglePhaseInvert(RoutingEdgeId),
    ToggleMute(BusNodeId),
    ToggleSolo(BusNodeId),
    ToggleSoloSafe(BusNodeId),
    ResetDemoTopology,
    ClearSelection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BusMatrixRenderStats {
    pub primitive_count: usize,
    pub visible_rows: usize,
    pub visible_cols: usize,
    pub active_edges: usize,
    pub layer_count: usize,
    pub max_cumulative_latency_samples: u32,
    pub truncated_for_budget: bool,
    pub has_rgba_color: bool,
}

#[derive(Debug, Clone)]
pub struct BusMatrixRoutingUiState {
    pub graph: BusMatrixRoutingGraph,
    pub theme_id: DawThemeId,
    pub kind_filter: BusMatrixFilterKind,
    pub tap_filter: BusMatrixTapFilter,
    pub selected_cell: Option<MatrixCellCoord>,
    pub hovered_cell: Option<MatrixCellCoord>,
    pub selected_edge_id: Option<RoutingEdgeId>,
    pub sample_rate_hz: f64,
    pub status_message: String,
    pub last_error: Option<String>,
    pub last_plan: Option<ExecutionPlan>,
    pub last_checksum: u64,
    pub last_render_stats: BusMatrixRenderStats,
}

impl Default for BusMatrixRoutingUiState {
    fn default() -> Self {
        Self::new_demo()
    }
}

impl BusMatrixRoutingUiState {
    pub fn new_demo() -> Self {
        let graph = default_demo_graph();
        let mut state = Self {
            graph,
            theme_id: DawThemeId::Dark,
            kind_filter: BusMatrixFilterKind::All,
            tap_filter: BusMatrixTapFilter::All,
            selected_cell: None,
            hovered_cell: None,
            selected_edge_id: None,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            status_message: COPY_STATUS_READY.to_owned(),
            last_error: None,
            last_plan: None,
            last_checksum: 0,
            last_render_stats: BusMatrixRenderStats::default(),
        };
        state.recompute_plan();
        state
    }

    pub fn from_graph(graph: BusMatrixRoutingGraph, theme_id: DawThemeId) -> Self {
        let mut state = Self {
            graph,
            theme_id,
            kind_filter: BusMatrixFilterKind::All,
            tap_filter: BusMatrixTapFilter::All,
            selected_cell: None,
            hovered_cell: None,
            selected_edge_id: None,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            status_message: COPY_STATUS_READY.to_owned(),
            last_error: None,
            last_plan: None,
            last_checksum: 0,
            last_render_stats: BusMatrixRenderStats::default(),
        };
        state.recompute_plan();
        state
    }

    pub fn recompute_plan(&mut self) {
        self.last_plan = self.graph.build_execution_plan().ok();
        self.last_checksum = self.graph.deterministic_checksum_fnv1a64().unwrap_or(0);
    }

    pub fn visible_source_nodes(&self) -> Vec<&BusNode> {
        let mut list: Vec<&BusNode> = self
            .graph
            .nodes()
            .values()
            .filter(|node| self.kind_filter.matches(node.kind))
            .collect();
        list.sort_by_key(|node| (bus_kind_sort_rank(node.kind), node.id));
        list
    }

    pub fn visible_target_nodes(&self) -> Vec<&BusNode> {
        let mut list: Vec<&BusNode> = self
            .graph
            .nodes()
            .values()
            .filter(|node| !matches!(node.kind, BusKind::Track))
            .filter(|node| {
                self.kind_filter.matches(node.kind) || matches!(node.kind, BusKind::Master)
            })
            .collect();
        list.sort_by_key(|node| (bus_kind_sort_rank(node.kind), node.id));
        list
    }

    pub fn find_edge(&self, source: BusNodeId, target: BusNodeId) -> Option<&RoutingEdge> {
        self.graph
            .edges()
            .values()
            .find(|edge| edge.source == source && edge.target == target)
    }

    pub fn node_layer_index(&self, node_id: BusNodeId) -> Option<usize> {
        let plan = self.last_plan.as_ref()?;
        plan.layers
            .iter()
            .position(|layer| layer.iter().any(|id| *id == node_id))
    }

    pub fn node_cumulative_latency(&self, node_id: BusNodeId) -> u32 {
        self.last_plan
            .as_ref()
            .and_then(|plan| plan.cumulative_latency_samples.get(&node_id).copied())
            .or_else(|| self.graph.node(node_id).map(|node| node.latency_samples))
            .unwrap_or(0)
    }

    pub fn max_cumulative_latency(&self) -> u32 {
        self.last_plan
            .as_ref()
            .and_then(|plan| plan.cumulative_latency_samples.values().copied().max())
            .unwrap_or(0)
    }

    pub fn layer_count(&self) -> usize {
        self.last_plan
            .as_ref()
            .map(|plan| plan.layers.len())
            .unwrap_or(0)
    }

    pub fn active_edge_count(&self) -> usize {
        self.graph
            .edges()
            .values()
            .filter(|edge| edge.enabled && self.tap_filter.matches(edge.tap_point))
            .count()
    }

    pub fn apply_action(&mut self, action: BusMatrixUiAction) -> Result<(), BusMatrixError> {
        self.last_error = None;
        match action {
            BusMatrixUiAction::SelectTheme(theme_id) => {
                self.theme_id = theme_id;
                self.status_message = COPY_STATUS_THEME_SWITCHED.to_owned();
                Ok(())
            }
            BusMatrixUiAction::SetFilterKind(kind_filter) => {
                self.kind_filter = kind_filter;
                self.status_message = COPY_STATUS_FILTER_UPDATED.to_owned();
                Ok(())
            }
            BusMatrixUiAction::SetTapFilter(tap_filter) => {
                self.tap_filter = tap_filter;
                self.status_message = COPY_STATUS_FILTER_UPDATED.to_owned();
                Ok(())
            }
            BusMatrixUiAction::SelectCell { source, target } => {
                self.selected_cell = Some(MatrixCellCoord { source, target });
                self.selected_edge_id = self.find_edge(source, target).map(|edge| edge.id);
                Ok(())
            }
            BusMatrixUiAction::HoverCell(coord) => {
                self.hovered_cell = coord;
                Ok(())
            }
            BusMatrixUiAction::ToggleEdge { source, target } => {
                self.selected_cell = Some(MatrixCellCoord { source, target });
                if let Some(existing) = self.find_edge(source, target).map(|e| (e.id, e.enabled)) {
                    let next_enabled = !existing.1;
                    self.graph.set_edge_enabled(existing.0, next_enabled)?;
                    self.selected_edge_id = Some(existing.0);
                    self.status_message = if next_enabled {
                        COPY_STATUS_EDGE_TOGGLED_ON.to_owned()
                    } else {
                        COPY_STATUS_EDGE_TOGGLED_OFF.to_owned()
                    };
                    self.recompute_plan();
                    Ok(())
                } else {
                    match self.graph.add_edge(
                        source,
                        target,
                        0.0,
                        0.0,
                        RoutingTapPoint::PostFader,
                        false,
                        true,
                    ) {
                        Ok(edge_id) => {
                            self.selected_edge_id = Some(edge_id);
                            self.status_message = COPY_STATUS_EDGE_ADDED.to_owned();
                            self.recompute_plan();
                            Ok(())
                        }
                        Err(err) => {
                            self.record_error(&err);
                            Err(err)
                        }
                    }
                }
            }
            BusMatrixUiAction::CycleTapPoint { source, target } => {
                let existing = self
                    .find_edge(source, target)
                    .map(|edge| (edge.id, edge.tap_point));
                let Some((edge_id, current_tap)) = existing else {
                    let err = BusMatrixError::EdgeNotFound {
                        edge: RoutingEdgeId::new(0),
                    };
                    self.record_error(&err);
                    return Err(err);
                };
                let next_tap = next_tap_point(current_tap);
                let mut snapshot = self.graph.to_snapshot();
                if let Some(edge) = snapshot.edges.get_mut(&edge_id) {
                    edge.tap_point = next_tap;
                }
                match BusMatrixRoutingGraph::from_snapshot(snapshot) {
                    Ok(updated) => {
                        self.graph = updated;
                        self.selected_cell = Some(MatrixCellCoord { source, target });
                        self.selected_edge_id = Some(edge_id);
                        self.status_message = COPY_STATUS_TAP_CYCLED.to_owned();
                        self.recompute_plan();
                        Ok(())
                    }
                    Err(err) => {
                        self.record_error(&err);
                        Err(err)
                    }
                }
            }
            BusMatrixUiAction::AdjustGainDb { edge_id, delta_db } => {
                let Some(current) = self.graph.edge(edge_id).map(|edge| edge.gain_db) else {
                    let err = BusMatrixError::EdgeNotFound { edge: edge_id };
                    self.record_error(&err);
                    return Err(err);
                };
                let next_gain = (current + delta_db).clamp(MIN_SEND_GAIN_DB, MAX_SEND_GAIN_DB);
                self.graph.set_edge_gain_db(edge_id, next_gain)?;
                self.selected_edge_id = Some(edge_id);
                self.status_message = COPY_STATUS_GAIN_UPDATED.to_owned();
                self.recompute_plan();
                Ok(())
            }
            BusMatrixUiAction::AdjustPan { edge_id, delta_pan } => {
                let Some(current) = self.graph.edge(edge_id).map(|edge| edge.pan) else {
                    let err = BusMatrixError::EdgeNotFound { edge: edge_id };
                    self.record_error(&err);
                    return Err(err);
                };
                let next_pan = (current + delta_pan).clamp(MIN_PAN, MAX_PAN);
                self.graph.set_edge_pan(edge_id, next_pan)?;
                self.selected_edge_id = Some(edge_id);
                self.status_message = COPY_STATUS_PAN_UPDATED.to_owned();
                self.recompute_plan();
                Ok(())
            }
            BusMatrixUiAction::TogglePhaseInvert(edge_id) => {
                let mut snapshot = self.graph.to_snapshot();
                let Some(edge) = snapshot.edges.get_mut(&edge_id) else {
                    let err = BusMatrixError::EdgeNotFound { edge: edge_id };
                    self.record_error(&err);
                    return Err(err);
                };
                edge.phase_invert = !edge.phase_invert;
                let inverted = edge.phase_invert;
                match BusMatrixRoutingGraph::from_snapshot(snapshot) {
                    Ok(updated) => {
                        self.graph = updated;
                        self.selected_edge_id = Some(edge_id);
                        self.status_message = if inverted {
                            COPY_STATUS_PHASE_INVERTED.to_owned()
                        } else {
                            COPY_STATUS_PHASE_NORMAL.to_owned()
                        };
                        self.recompute_plan();
                        Ok(())
                    }
                    Err(err) => {
                        self.record_error(&err);
                        Err(err)
                    }
                }
            }
            BusMatrixUiAction::ToggleMute(node_id) => self.update_node_flag(
                node_id,
                |node| node.muted = !node.muted,
                COPY_STATUS_MUTE_UPDATED,
            ),
            BusMatrixUiAction::ToggleSolo(node_id) => self.update_node_flag(
                node_id,
                |node| node.solo = !node.solo,
                COPY_STATUS_SOLO_UPDATED,
            ),
            BusMatrixUiAction::ToggleSoloSafe(node_id) => self.update_node_flag(
                node_id,
                |node| node.solo_safe = !node.solo_safe,
                COPY_STATUS_SOLO_SAFE_UPDATED,
            ),
            BusMatrixUiAction::ResetDemoTopology => {
                self.graph = default_demo_graph();
                self.kind_filter = BusMatrixFilterKind::All;
                self.tap_filter = BusMatrixTapFilter::All;
                self.selected_cell = None;
                self.hovered_cell = None;
                self.selected_edge_id = None;
                self.status_message = COPY_STATUS_RESET.to_owned();
                self.recompute_plan();
                Ok(())
            }
            BusMatrixUiAction::ClearSelection => {
                self.selected_cell = None;
                self.selected_edge_id = None;
                self.status_message = COPY_STATUS_SELECTION_CLEARED.to_owned();
                Ok(())
            }
        }
    }

    fn update_node_flag<F>(
        &mut self,
        node_id: BusNodeId,
        mut mutate: F,
        status: &str,
    ) -> Result<(), BusMatrixError>
    where
        F: FnMut(&mut BusNode),
    {
        let mut snapshot = self.graph.to_snapshot();
        let Some(node) = snapshot.nodes.get_mut(&node_id) else {
            let err = BusMatrixError::NodeNotFound { node: node_id };
            self.record_error(&err);
            return Err(err);
        };
        mutate(node);
        match BusMatrixRoutingGraph::from_snapshot(snapshot) {
            Ok(updated) => {
                self.graph = updated;
                self.status_message = status.to_owned();
                self.recompute_plan();
                Ok(())
            }
            Err(err) => {
                self.record_error(&err);
                Err(err)
            }
        }
    }

    fn record_error(&mut self, err: &BusMatrixError) {
        let message = match err {
            BusMatrixError::FeedbackCycleDetected { summary, .. } => {
                format!("{COPY_ERROR_CYCLE_PREFIX}{summary}")
            }
            BusMatrixError::MasterCannotRouteOut { .. } => COPY_ERROR_MASTER_OUT.to_owned(),
            BusMatrixError::NodeNotFound { .. } => COPY_ERROR_NODE_MISSING.to_owned(),
            BusMatrixError::EdgeNotFound { .. } => COPY_ERROR_EDGE_MISSING.to_owned(),
            _ => err.to_string(),
        };
        self.last_error = Some(message.clone());
        self.status_message = message;
    }

    pub fn node_latency_map(&self) -> BTreeMap<BusNodeId, u32> {
        let mut result = BTreeMap::new();
        for id in self.graph.nodes().keys() {
            result.insert(*id, self.node_cumulative_latency(*id));
        }
        result
    }
}

pub const fn bus_kind_sort_rank(kind: BusKind) -> u8 {
    match kind {
        BusKind::Track => 0,
        BusKind::SubGroup => 1,
        BusKind::AuxFx => 2,
        BusKind::Sidechain => 3,
        BusKind::Master => 4,
    }
}

pub const fn next_tap_point(current: RoutingTapPoint) -> RoutingTapPoint {
    match current {
        RoutingTapPoint::PreFader => RoutingTapPoint::PostFader,
        RoutingTapPoint::PostFader => RoutingTapPoint::PostFx,
        RoutingTapPoint::PostFx => RoutingTapPoint::PreFader,
    }
}

pub fn default_demo_graph() -> BusMatrixRoutingGraph {
    let mut graph = BusMatrixRoutingGraph::new();
    let nodes = [
        (
            1,
            COPY_NODE_VOCAL,
            BusKind::Track,
            2,
            128,
            false,
            false,
            false,
        ),
        (
            2,
            COPY_NODE_DRUMS,
            BusKind::Track,
            2,
            64,
            false,
            false,
            false,
        ),
        (
            3,
            COPY_NODE_BASS,
            BusKind::Track,
            1,
            96,
            false,
            false,
            false,
        ),
        (
            4,
            COPY_NODE_GUITAR,
            BusKind::Track,
            2,
            160,
            false,
            false,
            false,
        ),
        (
            10,
            COPY_NODE_VOCAL_GROUP,
            BusKind::SubGroup,
            2,
            192,
            false,
            false,
            true,
        ),
        (
            11,
            COPY_NODE_RHYTHM_GROUP,
            BusKind::SubGroup,
            2,
            128,
            false,
            false,
            true,
        ),
        (
            20,
            COPY_NODE_PLATE_REVERB,
            BusKind::AuxFx,
            2,
            256,
            false,
            false,
            true,
        ),
        (
            30,
            COPY_NODE_SIDECHAIN_BUS,
            BusKind::Sidechain,
            1,
            32,
            false,
            false,
            true,
        ),
        (
            100,
            COPY_NODE_MASTER_OUT,
            BusKind::Master,
            2,
            64,
            false,
            false,
            true,
        ),
    ];
    for (id, name, kind, channels, latency_samples, muted, solo, solo_safe) in nodes {
        let _ = graph.add_node(BusNode {
            id: BusNodeId::new(id),
            name: name.to_owned(),
            kind,
            channels,
            latency_samples,
            muted,
            solo,
            solo_safe,
        });
    }
    let edges = [
        (1, 10, 0.0, 0.0, RoutingTapPoint::PostFader, false, true),
        (1, 20, -10.5, 0.0, RoutingTapPoint::PostFx, false, true),
        (2, 11, 0.0, 0.0, RoutingTapPoint::PostFader, false, true),
        (2, 30, -3.0, 0.0, RoutingTapPoint::PreFader, false, true),
        (3, 11, -1.5, 0.0, RoutingTapPoint::PostFader, false, true),
        (4, 11, -2.0, -0.35, RoutingTapPoint::PostFader, true, true),
        (4, 20, -14.0, 0.25, RoutingTapPoint::PostFader, false, false),
        (10, 100, 0.0, 0.0, RoutingTapPoint::PostFader, false, true),
        (11, 100, -1.0, 0.0, RoutingTapPoint::PostFader, false, true),
        (20, 100, -8.0, 0.0, RoutingTapPoint::PostFader, false, true),
        (30, 100, -18.0, 0.0, RoutingTapPoint::PreFader, false, false),
    ];
    for (source, target, gain_db, pan, tap_point, phase_invert, enabled) in edges {
        let _ = graph.add_edge(
            BusNodeId::new(source),
            BusNodeId::new(target),
            gain_db,
            pan,
            tap_point,
            phase_invert,
            enabled,
        );
    }
    graph
}
