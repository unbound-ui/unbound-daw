mod clip_compile;
mod compiler;
mod factory;
mod m6_compile;
mod modular_compile;
mod runtime;
mod spatial_reverb_compile;

use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::audio_elastic::load_project_audio_elastic;
use unbound_daw_core::group_bus::validate_group_bus_routing;
use unbound_daw_core::id::{
    AutomationLaneId, BusId, ModulationRouteId, ModulatorId, PatchNodeId, ProjectRevision, SendId,
    TrackId,
};
use unbound_daw_core::model::{BusKind, ModelError, Project};
use unbound_daw_core::timebase::SampleRate;

use crate::audio_clip::AudioAssetStore;
use crate::automation::{
    CompiledAutomationLanePatch, CompiledAutomationMatrix, CompiledParamTarget,
};
use crate::group_bus_mix::GroupBusMixAdapter;
use crate::nodes::{SoftLimiter, SoftLimiterParams};
use crate::pdc_graph::{
    DEFAULT_MAX_PDC_DELAY_SAMPLES, PdcEdgeId, PdcEdgeKind, PdcEdgeSpec, PdcGraphSpec, PdcNodeId,
    PdcNodeKind, PdcNodeSpec, SolvedPdcPlan, StereoDelayLineF64,
};
use crate::tempo::TempoIntegrator;
use crate::{BLOCK_FRAMES, DspError, DspNodeRegistry, RenderSeed};

use compiler::{
    ResampledStereoCache, compile_bus, compile_fx_chain, compile_track,
    compute_solo_mute_audibility, topo_sort_buses,
};
use m6_compile::CompiledM6State;
pub use m6_compile::{M6DspTelemetry, MAX_M6_TELEMETRY_SLOTS, SessionSlotTelemetry};
pub use modular_compile::{
    CompiledModularState, MODULAR_PORT_PEAK_LEN, MODULAR_SCOPE_PREVIEW_LEN, ModularDspTelemetry,
    build_cv_units_from_patch, build_plan_layout_from_core, map_core_macro_curve,
    map_core_module_kind, map_core_signal_domain,
};
pub use runtime::{
    ChannelBlockMeter, CompiledBus, CompiledFrozenBuffer, CompiledFxChain, CompiledNode,
    CompiledSend, CompiledTrack, MasterDcBlocker, MidiEventKind, ScheduledMidiEvent,
    TrackLoadMetric, equal_power_pan_gains,
};
pub use spatial_reverb_compile::{
    CompiledSpatialReverbState, DEFAULT_MODE_CROSSFADE_FRAMES, MAX_SPATIAL_REVERB_IR_PARTITIONS,
    SpatialReverbDspTelemetry, SpatialReverbEngineMode, SpatialReverbRtParams,
    map_core_early_to_dsp, map_core_partitions_to_dsp, map_core_tail_to_dsp,
};

#[derive(Debug, Clone)]
pub struct CompiledRenderPlan {
    revision: ProjectRevision,
    sample_rate: SampleRate,
    seed: RenderSeed,
    pub(crate) tempo_integrator: TempoIntegrator,
    pub(crate) tracks: Vec<CompiledTrack>,
    pub(crate) buses: Vec<CompiledBus>,
    pub(crate) master_fx: Option<CompiledFxChain>,
    pub(crate) automation: CompiledAutomationMatrix,
    pub(crate) master_l: [f64; BLOCK_FRAMES],
    pub(crate) master_r: [f64; BLOCK_FRAMES],
    pub(crate) dc_blocker: MasterDcBlocker,
    pub(crate) safety_limiter: SoftLimiter,
    pub(crate) group_bus_adapter: Option<GroupBusMixAdapter>,
    pub(crate) use_group_bus_fast_path: bool,
    pub(crate) m6: CompiledM6State,
    pub(crate) modular: CompiledModularState,
    pub(crate) spatial_reverb: CompiledSpatialReverbState,
    pub(crate) solved_pdc: Option<SolvedPdcPlan>,
}

impl CompiledRenderPlan {
    pub fn compile(
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        registry: &DspNodeRegistry,
    ) -> Result<Self, DspError> {
        Self::compile_with_assets(
            project,
            sample_rate,
            seed,
            registry,
            &AudioAssetStore::new(),
        )
    }

    pub fn compile_with_assets(
        project: &Arc<Project>,
        sample_rate: SampleRate,
        seed: RenderSeed,
        registry: &DspNodeRegistry,
        assets: &AudioAssetStore,
    ) -> Result<Self, DspError> {
        project.validate(registry)?;
        if !project.buses.is_empty() && validate_group_bus_routing(project).is_err() {
            return Err(DspError::Model(ModelError::BusRoutingCycle));
        }
        let elastic_state = load_project_audio_elastic(project).unwrap_or_default();

        let tempo_integrator = TempoIntegrator::from_project(project, sample_rate)?;
        let bus_topo_ids = topo_sort_buses(&project.buses)?;
        let mut bus_idx_by_id: BTreeMap<BusId, usize> = BTreeMap::new();
        for (idx, &bus_id) in bus_topo_ids.iter().enumerate() {
            bus_idx_by_id.insert(bus_id, idx);
        }

        let (track_audibility, bus_audibility) = compute_solo_mute_audibility(project);
        let mut resampled_cache: ResampledStereoCache = BTreeMap::new();

        let mut tracks = Vec::with_capacity(project.tracks.len());
        for track in project.tracks.values() {
            let audible = track_audibility.get(&track.id).copied().unwrap_or(false);
            tracks.push(compile_track(
                track,
                &tempo_integrator,
                sample_rate,
                seed,
                audible,
                &bus_idx_by_id,
                registry,
                assets,
                &mut resampled_cache,
                &elastic_state,
            )?);
        }

        let mut buses = Vec::with_capacity(bus_topo_ids.len());
        for &bus_id in &bus_topo_ids {
            let bus = project
                .buses
                .get(&bus_id)
                .ok_or(ModelError::DanglingBusOutputBus {
                    bus_id,
                    target_bus_id: bus_id,
                })?;
            let audible = bus_audibility.get(&bus_id).copied().unwrap_or(false);
            buses.push(compile_bus(
                bus,
                sample_rate,
                seed,
                audible,
                &bus_idx_by_id,
                registry,
            )?);
        }

        let master_fx = match &project.master_fx {
            Some(graph) => Some(compile_fx_chain(
                graph,
                sample_rate,
                seed,
                0xA5A5_5A5A,
                registry,
            )?),
            None => None,
        };

        let automation = CompiledAutomationMatrix::compile(
            project,
            &tracks,
            &buses,
            master_fx.as_ref(),
            &tempo_integrator,
            seed,
            registry,
        )?;
        let mut track_latencies: BTreeMap<TrackId, usize> = BTreeMap::new();
        for track in &tracks {
            track_latencies.insert(track.id, track.latency_samples());
        }
        let mut bus_latencies: BTreeMap<BusId, usize> = BTreeMap::new();
        for bus in &buses {
            bus_latencies.insert(bus.id, bus.latency_samples());
        }
        let solved_pdc = solve_and_apply_pdc(&mut tracks, &mut buses, master_fx.as_ref());
        let group_bus_adapter = GroupBusMixAdapter::from_project(
            project,
            sample_rate,
            &track_latencies,
            &bus_latencies,
        )
        .ok();
        let has_active_bus_fx = project.buses.values().any(|b| {
            b.fx_chain
                .nodes
                .values()
                .any(|n| !n.bypass && n.kind.as_str() != crate::NODE_KIND_OUTPUT)
        });
        let m6 = CompiledM6State::compile(
            project,
            &mut tracks,
            &tempo_integrator,
            sample_rate,
            seed,
            assets,
            &mut resampled_cache,
        )?;
        let modular = CompiledModularState::compile(project, sample_rate, seed);
        let spatial_reverb = CompiledSpatialReverbState::compile(project, sample_rate, seed);
        let use_group_bus_fast_path = group_bus_adapter.is_some()
            && !buses.is_empty()
            && tracks.iter().all(|t| t.sends.is_empty())
            && buses.iter().all(|b| b.kind == BusKind::Group)
            && !has_active_bus_fx
            && !m6.has_active_m6_stage;

        let sr_hz = f64::from(sample_rate.get());
        Ok(Self {
            revision: project.revision,
            sample_rate,
            seed,
            tempo_integrator,
            tracks,
            buses,
            master_fx,
            automation,
            master_l: [0.0; BLOCK_FRAMES],
            master_r: [0.0; BLOCK_FRAMES],
            dc_blocker: MasterDcBlocker::new(sample_rate),
            safety_limiter: SoftLimiter::with_ceiling_and_sample_rate(
                SoftLimiterParams {
                    threshold_db: -0.5,
                    drive_db: 0.0,
                    output_gain_db: 0.0,
                },
                0.995,
                sr_hz,
            ),
            group_bus_adapter,
            use_group_bus_fast_path,
            m6,
            modular,
            spatial_reverb,
            solved_pdc,
        })
    }

    pub const fn revision(&self) -> ProjectRevision {
        self.revision
    }

    pub fn tempo_integrator(&self) -> &TempoIntegrator {
        &self.tempo_integrator
    }

    pub const fn sample_rate(&self) -> SampleRate {
        self.sample_rate
    }

    pub const fn seed(&self) -> RenderSeed {
        self.seed
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    pub fn bus_count(&self) -> usize {
        self.buses.len()
    }

    pub fn group_bus_adapter(&self) -> Option<&GroupBusMixAdapter> {
        self.group_bus_adapter.as_ref()
    }

    pub fn group_bus_adapter_mut(&mut self) -> Option<&mut GroupBusMixAdapter> {
        self.group_bus_adapter.as_mut()
    }

    pub const fn uses_group_bus_fast_path(&self) -> bool {
        self.use_group_bus_fast_path
    }

    pub fn track_audible(&self, track_id: TrackId) -> Option<bool> {
        self.tracks
            .iter()
            .find(|t| t.id == track_id)
            .map(|t| t.audible)
    }

    pub fn track_is_frozen_bypass(&self, track_id: TrackId) -> Option<bool> {
        self.tracks
            .iter()
            .find(|t| t.id == track_id)
            .map(CompiledTrack::is_frozen_bypass)
    }

    pub fn track_active_dsp_nodes(&self, track_id: TrackId) -> Option<usize> {
        self.tracks
            .iter()
            .find(|t| t.id == track_id)
            .map(CompiledTrack::active_dsp_nodes)
    }

    pub fn track_compiled_node_count(&self, track_id: TrackId) -> Option<usize> {
        self.tracks
            .iter()
            .find(|t| t.id == track_id)
            .map(CompiledTrack::compiled_node_count)
    }

    pub fn track_scheduled_midi_event_count(&self, track_id: TrackId) -> Option<usize> {
        self.tracks
            .iter()
            .find(|t| t.id == track_id)
            .map(CompiledTrack::scheduled_midi_event_count)
    }

    pub fn frozen_bypass_track_count(&self) -> usize {
        self.tracks.iter().filter(|t| t.is_frozen_bypass()).count()
    }

    pub fn total_active_track_dsp_nodes(&self) -> usize {
        self.tracks
            .iter()
            .map(CompiledTrack::active_dsp_nodes)
            .sum()
    }

    pub fn total_active_voices(&self) -> usize {
        self.tracks
            .iter()
            .map(CompiledTrack::active_voice_count)
            .sum()
    }

    pub fn track_load_metrics(&self) -> impl Iterator<Item = TrackLoadMetric> + '_ {
        self.tracks.iter().map(CompiledTrack::load_metric)
    }

    pub fn bus_audible(&self, bus_id: BusId) -> Option<bool> {
        self.buses
            .iter()
            .find(|b| b.id == bus_id)
            .map(|b| b.audible)
    }

    pub fn track_meters(&self) -> impl Iterator<Item = ChannelBlockMeter> + '_ {
        self.tracks.iter().map(|t| t.meter)
    }

    pub fn bus_meters(&self) -> impl Iterator<Item = ChannelBlockMeter> + '_ {
        self.buses.iter().map(|b| b.meter)
    }

    pub fn track_latency_samples(&self, track_id: TrackId) -> Option<usize> {
        self.tracks
            .iter()
            .find(|t| t.id == track_id)
            .map(CompiledTrack::latency_samples)
    }

    pub fn solved_pdc_plan(&self) -> Option<&SolvedPdcPlan> {
        self.solved_pdc.as_ref()
    }

    pub fn total_latency_samples(&self) -> usize {
        if let Some(pdc) = &self.solved_pdc {
            return pdc.total_graph_latency_samples;
        }
        let max_track = self
            .tracks
            .iter()
            .map(CompiledTrack::latency_samples)
            .max()
            .unwrap_or(0);
        let max_bus = self
            .buses
            .iter()
            .map(CompiledBus::latency_samples)
            .max()
            .unwrap_or(0);
        let master = self
            .master_fx
            .as_ref()
            .map_or(0, CompiledFxChain::latency_samples);
        max_track.saturating_add(max_bus).saturating_add(master)
    }

    pub fn master_gain_reduction_db(&self) -> f32 {
        let fx_gr = self
            .master_fx
            .as_ref()
            .map_or(0.0_f32, CompiledFxChain::gain_reduction_db);
        fx_gr.min(self.safety_limiter.gain_reduction_db())
    }

    pub fn track_gain_reductions(&self) -> impl Iterator<Item = (TrackId, f32)> + '_ {
        self.tracks.iter().map(|t| (t.id, t.gain_reduction_db()))
    }

    pub fn sync_tempo_bpm(&mut self, bpm: f64) {
        for track in &mut self.tracks {
            track.set_tempo_bpm(bpm);
        }
        for bus in &mut self.buses {
            bus.set_tempo_bpm(bpm);
        }
        if let Some(master_fx) = &mut self.master_fx {
            master_fx.set_tempo_bpm(bpm);
        }
    }

    pub fn set_track_gain_pan(&mut self, track_id: TrackId, gain_db: f64, pan: f64) -> bool {
        for (track_idx, track) in self.tracks.iter_mut().enumerate() {
            if track.id == track_id {
                track.set_gain_pan(gain_db, pan);
                self.automation
                    .update_base_value(CompiledParamTarget::TrackGainDb { track_idx }, gain_db);
                self.automation
                    .update_base_value(CompiledParamTarget::TrackPan { track_idx }, pan);
                if let Some(adapter) = &mut self.group_bus_adapter {
                    let _ = adapter.set_track_gain_pan(track_id, gain_db, pan);
                }
                return true;
            }
        }
        false
    }

    pub fn set_track_send_gain(
        &mut self,
        track_id: TrackId,
        send_id: SendId,
        gain_db: f64,
        enabled: bool,
    ) -> bool {
        for (track_idx, track) in self.tracks.iter_mut().enumerate() {
            if track.id == track_id {
                for (send_idx, send) in track.sends.iter_mut().enumerate() {
                    if send.id == send_id {
                        send.set_gain(gain_db, enabled);
                        self.automation.update_base_value(
                            CompiledParamTarget::TrackSendGainDb {
                                track_idx,
                                send_idx,
                            },
                            gain_db,
                        );
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn set_bus_gain_pan(&mut self, bus_id: BusId, gain_db: f64, pan: f64) -> bool {
        for (bus_idx, bus) in self.buses.iter_mut().enumerate() {
            if bus.id == bus_id {
                bus.set_gain_pan(gain_db, pan);
                self.automation
                    .update_base_value(CompiledParamTarget::BusGainDb { bus_idx }, gain_db);
                self.automation
                    .update_base_value(CompiledParamTarget::BusPan { bus_idx }, pan);
                if let Some(adapter) = &mut self.group_bus_adapter {
                    let _ = adapter.set_bus_gain_pan(bus_id, gain_db, pan);
                }
                return true;
            }
        }
        false
    }

    pub fn set_node_float_param(
        &mut self,
        node_id: PatchNodeId,
        param_hash: u64,
        value: f64,
    ) -> bool {
        for (track_idx, track) in self.tracks.iter_mut().enumerate() {
            for (node_idx, node) in track.nodes.iter_mut().enumerate() {
                if node.node_id == node_id {
                    self.automation.update_base_value(
                        CompiledParamTarget::TrackNodeParam {
                            track_idx,
                            node_idx,
                            param_hash,
                        },
                        value,
                    );
                    return node.processor.set_float_param_by_hash(param_hash, value);
                }
            }
        }
        for (bus_idx, bus) in self.buses.iter_mut().enumerate() {
            for (node_idx, node) in bus.nodes.iter_mut().enumerate() {
                if node.node_id == node_id {
                    self.automation.update_base_value(
                        CompiledParamTarget::BusNodeParam {
                            bus_idx,
                            node_idx,
                            param_hash,
                        },
                        value,
                    );
                    return node.processor.set_float_param_by_hash(param_hash, value);
                }
            }
        }
        if let Some(master) = &mut self.master_fx {
            for (node_idx, node) in master.nodes.iter_mut().enumerate() {
                if node.node_id == node_id {
                    self.automation.update_base_value(
                        CompiledParamTarget::MasterNodeParam {
                            node_idx,
                            param_hash,
                        },
                        value,
                    );
                    return node.processor.set_float_param_by_hash(param_hash, value);
                }
            }
        }
        false
    }

    pub fn set_node_enum_index(
        &mut self,
        node_id: PatchNodeId,
        param_hash: u64,
        index: u16,
    ) -> bool {
        for track in &mut self.tracks {
            for node in &mut track.nodes {
                if node.node_id == node_id {
                    return node.processor.set_enum_index_by_hash(param_hash, index);
                }
            }
        }
        for bus in &mut self.buses {
            for node in &mut bus.nodes {
                if node.node_id == node_id {
                    return node.processor.set_enum_index_by_hash(param_hash, index);
                }
            }
        }
        if let Some(master) = &mut self.master_fx {
            for node in &mut master.nodes {
                if node.node_id == node_id {
                    return node.processor.set_enum_index_by_hash(param_hash, index);
                }
            }
        }
        false
    }

    pub fn set_modulator_rate(
        &mut self,
        modulator_id: ModulatorId,
        rate_hz: f64,
        enabled: bool,
    ) -> bool {
        self.automation
            .set_modulator_rate(modulator_id, rate_hz, enabled)
    }

    pub fn set_modulation_route_depth(
        &mut self,
        route_id: ModulationRouteId,
        depth: f64,
        enabled: bool,
    ) -> bool {
        self.automation
            .set_modulation_route_depth(route_id, depth, enabled)
    }

    pub fn set_automation_lane_enabled(
        &mut self,
        lane_id: AutomationLaneId,
        enabled: bool,
    ) -> bool {
        self.automation
            .set_automation_lane_enabled(lane_id, enabled)
    }

    pub fn apply_automation_lane_patch(&mut self, patch: &mut CompiledAutomationLanePatch) -> bool {
        self.automation.apply_lane_patch(patch)
    }

    pub fn set_node_bypass(&mut self, node_id: PatchNodeId, bypass: bool) -> bool {
        for track in &mut self.tracks {
            for node in &mut track.nodes {
                if node.node_id == node_id {
                    node.set_bypass(bypass);
                    return true;
                }
            }
        }
        for bus in &mut self.buses {
            for node in &mut bus.nodes {
                if node.node_id == node_id {
                    node.set_bypass(bypass);
                    return true;
                }
            }
        }
        if let Some(master) = &mut self.master_fx {
            for node in &mut master.nodes {
                if node.node_id == node_id {
                    node.set_bypass(bypass);
                    return true;
                }
            }
        }
        false
    }

    pub fn release_sequence_notes(&mut self) {
        for track in &mut self.tracks {
            track.release_sequence_notes();
        }
        self.automation.release_all_adsr();
    }

    pub fn all_notes_off(&mut self) {
        for track in &mut self.tracks {
            track.all_notes_off();
        }
        self.automation.release_all_adsr();
    }

    pub fn hard_fade(&mut self, fade_frames: usize) {
        for track in &mut self.tracks {
            track.hard_fade(fade_frames);
        }
    }

    pub fn set_workspace_playback_mode(&mut self, is_session: bool) {
        self.m6.set_workspace_playback_mode(is_session);
    }

    pub fn session_launch_slot(
        &mut self,
        track_id: TrackId,
        scene_id: unbound_daw_core::session_launcher::SceneId,
    ) {
        self.m6.session_launch_slot(track_id, scene_id);
    }

    pub fn session_trigger_scene(&mut self, scene_id: unbound_daw_core::session_launcher::SceneId) {
        self.m6.session_trigger_scene(scene_id);
    }

    pub fn session_stop_track(&mut self, track_id: TrackId) {
        self.m6.session_stop_track(track_id);
    }

    pub fn session_stop_all(&mut self) {
        self.m6.session_stop_all();
    }

    pub fn set_midi_fx_bypass(&mut self, track_id: TrackId, bypass: bool) -> bool {
        self.m6.set_midi_fx_bypass(track_id, bypass)
    }

    pub fn set_vca_group_gain(
        &mut self,
        group_id: unbound_daw_core::folder_vca::VcaGroupId,
        gain_db: f64,
    ) -> bool {
        self.m6.set_vca_group_gain(group_id, gain_db)
    }

    pub fn set_comping_audition_take(
        &mut self,
        group_id: unbound_daw_core::comping::TakeLaneGroupId,
        take_id: Option<unbound_daw_core::comping::TakeLaneId>,
    ) -> bool {
        self.m6.set_comping_audition_take(group_id, take_id)
    }

    pub fn m6_telemetry_snapshot(&self) -> M6DspTelemetry {
        self.m6.telemetry_snapshot()
    }

    pub fn set_modular_macro(&mut self, slot: u8, value: f32) {
        self.modular.set_macro_value(slot, value);
    }

    pub fn modular_telemetry_snapshot(
        &self,
    ) -> crate::modular_rack_engine_dsp::ModularTelemetrySnapshot {
        self.modular.telemetry_snapshot()
    }

    pub fn modular_dsp_telemetry(&self) -> ModularDspTelemetry {
        self.modular.dsp_telemetry()
    }

    pub fn modular_state(&self) -> &CompiledModularState {
        &self.modular
    }

    pub fn modular_state_mut(&mut self) -> &mut CompiledModularState {
        &mut self.modular
    }

    pub fn update_spatial_reverb_rt_params(&mut self, params: SpatialReverbRtParams) {
        self.spatial_reverb.update_rt_params(params);
    }

    pub fn spatial_reverb_dsp_telemetry(&self) -> SpatialReverbDspTelemetry {
        self.spatial_reverb.dsp_telemetry()
    }

    pub fn spatial_reverb_state(&self) -> &CompiledSpatialReverbState {
        &self.spatial_reverb
    }

    pub fn spatial_reverb_state_mut(&mut self) -> &mut CompiledSpatialReverbState {
        &mut self.spatial_reverb
    }
}

fn solve_and_apply_pdc(
    tracks: &mut [CompiledTrack],
    buses: &mut [CompiledBus],
    master_fx: Option<&CompiledFxChain>,
) -> Option<SolvedPdcPlan> {
    let mut nodes = Vec::with_capacity(tracks.len() + buses.len() + 1);
    let mut edges = Vec::new();
    let master_node = PdcNodeId(200_000);

    for (idx, track) in tracks.iter().enumerate() {
        let node_id = PdcNodeId(1 + idx as u64);
        nodes.push(PdcNodeSpec::new(
            node_id,
            PdcNodeKind::Track,
            track.latency_samples(),
        ));
        let target_node = match track.output_target {
            Some(bus_idx) => PdcNodeId(100_000 + bus_idx as u64),
            None => master_node,
        };
        edges.push(PdcEdgeSpec {
            id: PdcEdgeId(1 + idx as u64),
            from: node_id,
            to: target_node,
            kind: PdcEdgeKind::MainRoute,
            gain_linear: 1.0,
        });
        for (send_idx, send) in track.sends.iter().enumerate() {
            let kind = match send.tap {
                unbound_daw_core::model::SendTap::PreFader => PdcEdgeKind::PreFaderSend,
                unbound_daw_core::model::SendTap::PostFader => PdcEdgeKind::PostFaderSend,
            };
            edges.push(PdcEdgeSpec {
                id: PdcEdgeId(100_000 + (idx as u64) * 1024 + send_idx as u64),
                from: node_id,
                to: PdcNodeId(100_000 + send.target_bus_idx as u64),
                kind,
                gain_linear: 1.0,
            });
        }
    }

    for (idx, bus) in buses.iter().enumerate() {
        let node_id = PdcNodeId(100_000 + idx as u64);
        let kind = match bus.kind {
            BusKind::Group => PdcNodeKind::GroupBus,
            BusKind::Return => PdcNodeKind::AuxBus,
        };
        nodes.push(PdcNodeSpec::new(node_id, kind, bus.latency_samples()));
        let target_node = match bus.output_target {
            Some(parent_idx) => PdcNodeId(100_000 + parent_idx as u64),
            None => master_node,
        };
        edges.push(PdcEdgeSpec {
            id: PdcEdgeId(500_000 + idx as u64),
            from: node_id,
            to: target_node,
            kind: PdcEdgeKind::MainRoute,
            gain_linear: 1.0,
        });
    }

    let master_latency = master_fx.map_or(0, CompiledFxChain::latency_samples);
    nodes.push(PdcNodeSpec::new(
        master_node,
        PdcNodeKind::MasterBus,
        master_latency,
    ));

    let spec = PdcGraphSpec {
        nodes,
        edges,
        max_compensation_samples: DEFAULT_MAX_PDC_DELAY_SAMPLES,
    };
    let solved = SolvedPdcPlan::solve(&spec).ok()?;

    for (idx, track) in tracks.iter_mut().enumerate() {
        let comp = solved
            .edge_compensation(PdcEdgeId(1 + idx as u64))
            .map_or(0, |e| e.compensation_samples);
        track.pdc_compensation_samples = comp;
        track.pdc_delay = if comp > 0 {
            StereoDelayLineF64::new(comp, BLOCK_FRAMES, comp).ok()
        } else {
            None
        };
        for (send_idx, send) in track.sends.iter_mut().enumerate() {
            let s_comp = solved
                .edge_compensation(PdcEdgeId(100_000 + (idx as u64) * 1024 + send_idx as u64))
                .map_or(0, |e| e.compensation_samples);
            send.pdc_compensation_samples = s_comp;
            send.pdc_delay = if s_comp > 0 {
                StereoDelayLineF64::new(s_comp, BLOCK_FRAMES, s_comp).ok()
            } else {
                None
            };
        }
    }

    for (idx, bus) in buses.iter_mut().enumerate() {
        let comp = solved
            .edge_compensation(PdcEdgeId(500_000 + idx as u64))
            .map_or(0, |e| e.compensation_samples);
        bus.pdc_compensation_samples = comp;
        bus.pdc_delay = if comp > 0 {
            StereoDelayLineF64::new(comp, BLOCK_FRAMES, comp).ok()
        } else {
            None
        };
    }

    Some(solved)
}
