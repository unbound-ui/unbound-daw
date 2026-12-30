use std::collections::BTreeSet;

use unbound_daw_core::id::{BusId, TrackId};
use unbound_daw_core::sidechain_routing::{
    MAX_PARALLEL_DRY_WET, MAX_SIDECHAIN_FILTER_HZ, MAX_SIDECHAIN_FILTER_Q,
    MAX_SIDECHAIN_SOURCE_GAIN_DB, MIN_PARALLEL_DRY_WET, MIN_SIDECHAIN_FILTER_HZ,
    MIN_SIDECHAIN_FILTER_Q, MIN_SIDECHAIN_SOURCE_GAIN_DB, ParallelAudibilitySnapshot,
    ParallelBusPresetKind, ParallelBusWizard, SidechainFilterMode, SidechainFilterSpec,
    SidechainNodeId, SidechainRoutingGraph, SidechainTapPoint,
};
use unbound_daw_dsp::sidechain_bus::{
    DuckingTelemetryFrame, DuckingTelemetryRing, ParallelPhaseReport, PhaseCoherenceStatus,
};
use unbound_ui::theme::ThemeKind;

use super::copy::{
    COPY_STATUS_PARALLEL_CREATED, COPY_STATUS_PEAK_RESET, COPY_STATUS_READY,
    COPY_STATUS_ROUTE_ADDED, COPY_STATUS_ROUTE_REMOVED,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackEndpointInfo {
    pub id: TrackId,
    pub name: String,
    pub color_index: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusEndpointInfo {
    pub id: BusId,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SidechainRoutingAction {
    SelectSource(SidechainNodeId),
    SelectTarget(SidechainNodeId),
    SelectTapPoint(SidechainTapPoint),
    SetSourceGainDb(f64),
    SelectFilterMode(SidechainFilterMode),
    SetFilterCutoffHz(f64),
    SetFilterQ(f64),
    AddCurrentRoute,
    RemoveRoute(u64),
    ToggleRouteEnabled(u64),
    ToggleKeyListen(u64),
    ToggleMatrixCell {
        source: SidechainNodeId,
        target: SidechainNodeId,
    },
    ApplyParallelPreset {
        preset: ParallelBusPresetKind,
        source_tracks: Vec<TrackId>,
    },
    SetParallelDryWet {
        bus_id: BusId,
        dry_wet: f64,
    },
    ToggleParallelSoloSafe(BusId),
    ToggleParallelPhaseInvert(BusId),
    ToggleTrackSolo(TrackId),
    ResetDuckingPeak,
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone)]
pub struct SidechainRoutingViewState {
    pub graph: SidechainRoutingGraph,
    pub tracks: Vec<TrackEndpointInfo>,
    pub buses: Vec<BusEndpointInfo>,
    pub selected_source: SidechainNodeId,
    pub selected_target: SidechainNodeId,
    pub selected_fx_slot: usize,
    pub draft_tap_point: SidechainTapPoint,
    pub draft_source_gain_db: f64,
    pub draft_filter: SidechainFilterSpec,
    pub sample_rate_hz: f64,
    pub telemetry: DuckingTelemetryRing,
    pub phase_report: ParallelPhaseReport,
    pub soloed_tracks: BTreeSet<TrackId>,
    pub muted_tracks: BTreeSet<TrackId>,
    pub soloed_buses: BTreeSet<BusId>,
    pub muted_buses: BTreeSet<BusId>,
    pub theme: ThemeKind,
    pub status_message: String,
    pub error_message: Option<String>,
}

impl Default for SidechainRoutingViewState {
    fn default() -> Self {
        Self::demo_populated(ThemeKind::Dark)
    }
}

impl SidechainRoutingViewState {
    pub fn demo_populated(theme: ThemeKind) -> Self {
        let tracks = vec![
            TrackEndpointInfo {
                id: TrackId::new(1),
                name: "底鼓".to_string(),
                color_index: 1,
            },
            TrackEndpointInfo {
                id: TrackId::new(2),
                name: "军鼓".to_string(),
                color_index: 2,
            },
            TrackEndpointInfo {
                id: TrackId::new(3),
                name: "贝斯".to_string(),
                color_index: 5,
            },
            TrackEndpointInfo {
                id: TrackId::new(4),
                name: "主唱人声".to_string(),
                color_index: 9,
            },
            TrackEndpointInfo {
                id: TrackId::new(5),
                name: "铺底合成器".to_string(),
                color_index: 11,
            },
        ];

        let mut graph = SidechainRoutingGraph::new();
        let _ = graph.add_route(
            SidechainNodeId::Track(TrackId::new(1)),
            SidechainNodeId::Track(TrackId::new(3)),
            0,
            SidechainTapPoint::PostFader,
            0.0,
            SidechainFilterSpec {
                mode: SidechainFilterMode::HighPass,
                cutoff_hz: 110.0,
                q: 0.707,
            },
        );
        let _ = graph.add_route(
            SidechainNodeId::Track(TrackId::new(4)),
            SidechainNodeId::Track(TrackId::new(5)),
            0,
            SidechainTapPoint::PostFx,
            -1.5,
            SidechainFilterSpec {
                mode: SidechainFilterMode::BandPass,
                cutoff_hz: 1_400.0,
                q: 1.4,
            },
        );

        let drum_bus = ParallelBusWizard::apply_preset(
            &mut graph,
            ParallelBusPresetKind::DrumParallelCompression,
            vec![TrackId::new(1), TrackId::new(2)],
            None,
        );
        let vocal_bus = ParallelBusWizard::apply_preset(
            &mut graph,
            ParallelBusPresetKind::VocalParallelExcitement,
            vec![TrackId::new(4)],
            None,
        );

        let mut buses = Vec::new();
        if let Ok(bus) = drum_bus {
            buses.push(BusEndpointInfo {
                id: bus.bus_id,
                name: bus.name,
            });
        }
        if let Ok(bus) = vocal_bus {
            buses.push(BusEndpointInfo {
                id: bus.bus_id,
                name: bus.name,
            });
        }

        let mut telemetry = DuckingTelemetryRing::new();
        for i in 0..96 {
            let beat_phase = (i % 24) as f32 / 24.0;
            let pulse = (-beat_phase * 5.2).exp();
            let key_db = -42.0 + pulse * 38.0;
            let main_db = -14.0 + (i as f32 * 0.25).sin() * 2.5;
            let gr_db = (pulse * 9.8).clamp(0.0, 24.0);
            telemetry.push(DuckingTelemetryFrame::sanitized(key_db, main_db, gr_db));
        }

        Self {
            graph,
            tracks,
            buses,
            selected_source: SidechainNodeId::Track(TrackId::new(1)),
            selected_target: SidechainNodeId::Track(TrackId::new(3)),
            selected_fx_slot: 0,
            draft_tap_point: SidechainTapPoint::PostFader,
            draft_source_gain_db: 0.0,
            draft_filter: SidechainFilterSpec {
                mode: SidechainFilterMode::HighPass,
                cutoff_hz: 110.0,
                q: 0.707,
            },
            sample_rate_hz: 48_000.0,
            telemetry,
            phase_report: ParallelPhaseReport {
                correlation: 0.996,
                latency_delta_samples: 0,
                status: PhaseCoherenceStatus::Aligned,
                recommend_phase_invert: false,
            },
            soloed_tracks: BTreeSet::new(),
            muted_tracks: BTreeSet::new(),
            soloed_buses: BTreeSet::new(),
            muted_buses: BTreeSet::new(),
            theme,
            status_message: COPY_STATUS_READY.to_string(),
            error_message: None,
        }
    }

    pub fn node_display_name(&self, node: SidechainNodeId) -> String {
        match node {
            SidechainNodeId::Track(tid) => self
                .tracks
                .iter()
                .find(|t| t.id == tid)
                .map_or_else(|| node.display_label_zh(), |t| t.name.clone()),
            SidechainNodeId::Bus(bid) => self
                .buses
                .iter()
                .find(|b| b.id == bid)
                .map_or_else(|| node.display_label_zh(), |b| b.name.clone()),
        }
    }

    pub fn parallel_audibility(&self) -> ParallelAudibilitySnapshot {
        self.graph.evaluate_parallel_audibility(
            &self.soloed_tracks,
            &self.muted_tracks,
            &self.soloed_buses,
            &self.muted_buses,
        )
    }

    pub fn apply_action(&mut self, action: SidechainRoutingAction) -> bool {
        match action {
            SidechainRoutingAction::SelectSource(node) => {
                self.selected_source = node;
                self.error_message = None;
                true
            }
            SidechainRoutingAction::SelectTarget(node) => {
                self.selected_target = node;
                self.error_message = None;
                true
            }
            SidechainRoutingAction::SelectTapPoint(tap) => {
                self.draft_tap_point = tap;
                true
            }
            SidechainRoutingAction::SetSourceGainDb(db) => {
                if db.is_finite() {
                    self.draft_source_gain_db =
                        db.clamp(MIN_SIDECHAIN_SOURCE_GAIN_DB, MAX_SIDECHAIN_SOURCE_GAIN_DB);
                    true
                } else {
                    false
                }
            }
            SidechainRoutingAction::SelectFilterMode(mode) => {
                self.draft_filter.mode = mode;
                true
            }
            SidechainRoutingAction::SetFilterCutoffHz(hz) => {
                if hz.is_finite() {
                    self.draft_filter.cutoff_hz =
                        hz.clamp(MIN_SIDECHAIN_FILTER_HZ, MAX_SIDECHAIN_FILTER_HZ);
                    true
                } else {
                    false
                }
            }
            SidechainRoutingAction::SetFilterQ(q) => {
                if q.is_finite() {
                    self.draft_filter.q = q.clamp(MIN_SIDECHAIN_FILTER_Q, MAX_SIDECHAIN_FILTER_Q);
                    true
                } else {
                    false
                }
            }
            SidechainRoutingAction::AddCurrentRoute => {
                match self.graph.add_route(
                    self.selected_source,
                    self.selected_target,
                    self.selected_fx_slot,
                    self.draft_tap_point,
                    self.draft_source_gain_db,
                    self.draft_filter,
                ) {
                    Ok(_) => {
                        self.error_message = None;
                        self.status_message = COPY_STATUS_ROUTE_ADDED.to_string();
                        true
                    }
                    Err(err) => {
                        self.error_message = Some(err.to_string());
                        true
                    }
                }
            }
            SidechainRoutingAction::RemoveRoute(route_id) => {
                match self.graph.remove_route(route_id) {
                    Ok(_) => {
                        self.error_message = None;
                        self.status_message = COPY_STATUS_ROUTE_REMOVED.to_string();
                        true
                    }
                    Err(err) => {
                        self.error_message = Some(err.to_string());
                        true
                    }
                }
            }
            SidechainRoutingAction::ToggleRouteEnabled(route_id) => {
                let current = self.graph.route(route_id).map(|r| r.enabled);
                if let Some(enabled) = current {
                    let _ = self.graph.set_route_enabled(route_id, !enabled);
                    self.error_message = None;
                    true
                } else {
                    false
                }
            }
            SidechainRoutingAction::ToggleKeyListen(route_id) => {
                let current = self.graph.route(route_id).map(|r| r.key_listen);
                if let Some(active) = current {
                    let _ = self.graph.set_route_key_listen(route_id, !active);
                    self.error_message = None;
                    true
                } else {
                    false
                }
            }
            SidechainRoutingAction::ToggleMatrixCell { source, target } => {
                let existing_id = self
                    .graph
                    .routes()
                    .values()
                    .find(|r| r.source == source && r.target == target)
                    .map(|r| r.id);
                if let Some(id) = existing_id {
                    let _ = self.graph.remove_route(id);
                    self.error_message = None;
                    self.status_message = COPY_STATUS_ROUTE_REMOVED.to_string();
                } else {
                    match self.graph.add_route(
                        source,
                        target,
                        0,
                        self.draft_tap_point,
                        self.draft_source_gain_db,
                        self.draft_filter,
                    ) {
                        Ok(_) => {
                            self.error_message = None;
                            self.status_message = COPY_STATUS_ROUTE_ADDED.to_string();
                        }
                        Err(err) => {
                            self.error_message = Some(err.to_string());
                        }
                    }
                }
                true
            }
            SidechainRoutingAction::ApplyParallelPreset {
                preset,
                source_tracks,
            } => {
                let chosen = if source_tracks.is_empty() {
                    self.tracks.first().map(|t| vec![t.id]).unwrap_or_default()
                } else {
                    source_tracks
                };
                match ParallelBusWizard::apply_preset(&mut self.graph, preset, chosen, None) {
                    Ok(bus) => {
                        self.buses.push(BusEndpointInfo {
                            id: bus.bus_id,
                            name: bus.name,
                        });
                        self.error_message = None;
                        self.status_message = COPY_STATUS_PARALLEL_CREATED.to_string();
                        true
                    }
                    Err(err) => {
                        self.error_message = Some(err.to_string());
                        true
                    }
                }
            }
            SidechainRoutingAction::SetParallelDryWet { bus_id, dry_wet } => {
                let clamped = dry_wet.clamp(MIN_PARALLEL_DRY_WET, MAX_PARALLEL_DRY_WET);
                match self.graph.set_parallel_bus_dry_wet(bus_id, clamped) {
                    Ok(()) => {
                        self.error_message = None;
                        true
                    }
                    Err(err) => {
                        self.error_message = Some(err.to_string());
                        true
                    }
                }
            }
            SidechainRoutingAction::ToggleParallelSoloSafe(bus_id) => {
                let current = self.graph.parallel_bus(bus_id).map(|b| b.solo_safe);
                if let Some(flag) = current {
                    let _ = self.graph.set_parallel_bus_solo_safe(bus_id, !flag);
                    true
                } else {
                    false
                }
            }
            SidechainRoutingAction::ToggleParallelPhaseInvert(bus_id) => {
                let current = self.graph.parallel_bus(bus_id).map(|b| b.phase_invert);
                if let Some(flag) = current {
                    let _ = self.graph.set_parallel_bus_phase_invert(bus_id, !flag);
                    true
                } else {
                    false
                }
            }
            SidechainRoutingAction::ToggleTrackSolo(track_id) => {
                if !self.soloed_tracks.remove(&track_id) {
                    self.soloed_tracks.insert(track_id);
                }
                true
            }
            SidechainRoutingAction::ResetDuckingPeak => {
                self.telemetry.reset_peak();
                self.status_message = COPY_STATUS_PEAK_RESET.to_string();
                true
            }
            SidechainRoutingAction::SetTheme(theme) => {
                self.theme = theme;
                true
            }
        }
    }
}
