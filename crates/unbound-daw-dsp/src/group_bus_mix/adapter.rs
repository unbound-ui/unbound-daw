use std::collections::BTreeMap;

use unbound_daw_core::id::{BusId, TrackId};
use unbound_daw_core::model::{BusTarget, Project};
use unbound_daw_core::timebase::SampleRate;

use crate::BLOCK_FRAMES;
use crate::kernel::{BlockOutput, KernelEvent, RenderKernel};
use crate::plan::{ChannelBlockMeter, CompiledRenderPlan, CompiledTrack};

use super::engine::{GroupBusMixEngine, GroupBusOfflineRenderOutput};
use super::plan::{
    CompiledGroupBusPlan, GroupBusMixConfig, GroupBusMixError, GroupBusNodeSpec, GroupBusTrackSpec,
};

#[derive(Debug, Clone)]
pub struct GroupBusMixAdapter {
    engine: GroupBusMixEngine,
    bridge_track_l: Vec<[f64; BLOCK_FRAMES]>,
    bridge_track_r: Vec<[f64; BLOCK_FRAMES]>,
}

impl GroupBusMixAdapter {
    pub fn compile_from_specs(
        track_specs: &[GroupBusTrackSpec],
        bus_specs: &[GroupBusNodeSpec],
        config: GroupBusMixConfig,
    ) -> Result<CompiledGroupBusPlan, GroupBusMixError> {
        CompiledGroupBusPlan::compile(track_specs, bus_specs, config)
    }

    pub fn compile_from_project(
        project: &Project,
        sample_rate: SampleRate,
        track_latencies: &BTreeMap<TrackId, usize>,
        bus_latencies: &BTreeMap<BusId, usize>,
    ) -> Result<CompiledGroupBusPlan, GroupBusMixError> {
        let config = GroupBusMixConfig::new(sample_rate)?;
        let mut tracks = Vec::with_capacity(project.tracks.len());
        for track in project.tracks.values() {
            let target_bus_id = match track.output_target {
                BusTarget::Master => None,
                BusTarget::Bus(bus_id) => Some(bus_id),
            };
            tracks.push(GroupBusTrackSpec::new(
                track.id,
                target_bus_id,
                track.gain_db.get(),
                track.pan.get(),
                track.mute,
                track.solo,
                track_latencies.get(&track.id).copied().unwrap_or(0),
            ));
        }

        let mut buses = Vec::with_capacity(project.buses.len());
        for bus in project.buses.values() {
            let parent_bus_id = match bus.output_target {
                BusTarget::Master => None,
                BusTarget::Bus(parent_id) => Some(parent_id),
            };
            buses.push(GroupBusNodeSpec::new(
                bus.id,
                parent_bus_id,
                bus.gain_db.get(),
                bus.pan.get(),
                bus.mute,
                bus.solo,
                bus_latencies.get(&bus.id).copied().unwrap_or(0),
            ));
        }

        CompiledGroupBusPlan::compile(&tracks, &buses, config)
    }

    pub fn from_compiled_plan(plan: CompiledGroupBusPlan) -> Self {
        let track_count = plan.track_count();
        let engine = GroupBusMixEngine::new(plan);
        Self {
            engine,
            bridge_track_l: vec![[0.0_f64; BLOCK_FRAMES]; track_count],
            bridge_track_r: vec![[0.0_f64; BLOCK_FRAMES]; track_count],
        }
    }

    pub fn from_project(
        project: &Project,
        sample_rate: SampleRate,
        track_latencies: &BTreeMap<TrackId, usize>,
        bus_latencies: &BTreeMap<BusId, usize>,
    ) -> Result<Self, GroupBusMixError> {
        let plan =
            Self::compile_from_project(project, sample_rate, track_latencies, bus_latencies)?;
        Ok(Self::from_compiled_plan(plan))
    }

    pub fn plan(&self) -> &CompiledGroupBusPlan {
        self.engine.plan()
    }

    pub fn engine(&self) -> &GroupBusMixEngine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut GroupBusMixEngine {
        &mut self.engine
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        for buf in &mut self.bridge_track_l {
            buf.fill(0.0);
        }
        for buf in &mut self.bridge_track_r {
            buf.fill(0.0);
        }
    }

    pub const fn total_latency_samples(&self) -> usize {
        self.engine.plan().total_master_latency_samples()
    }

    pub fn mix_block_from_slices(
        &mut self,
        track_inputs: &[(&[f32], &[f32])],
        out: &mut BlockOutput,
    ) -> Result<(), GroupBusMixError> {
        self.engine.process_block(track_inputs, out)
    }

    pub fn mix_block_from_render_plan(
        &mut self,
        render_plan: &CompiledRenderPlan,
        out: &mut BlockOutput,
    ) -> Result<(), GroupBusMixError> {
        self.mix_block_from_tracks(&render_plan.tracks, out)
    }

    pub(crate) fn mix_block_from_tracks(
        &mut self,
        tracks: &[CompiledTrack],
        out: &mut BlockOutput,
    ) -> Result<(), GroupBusMixError> {
        self.copy_tracks_to_bridge(tracks)?;
        self.process_bridge_buffers(out)
    }

    pub(crate) fn mix_block_from_tracks_f64(
        &mut self,
        tracks: &[CompiledTrack],
        master_out_l: &mut [f64; BLOCK_FRAMES],
        master_out_r: &mut [f64; BLOCK_FRAMES],
    ) -> Result<(), GroupBusMixError> {
        self.copy_tracks_to_bridge(tracks)?;
        self.engine.process_block_fixed_f64_raw_master(
            &self.bridge_track_l,
            &self.bridge_track_r,
            master_out_l,
            master_out_r,
        )
    }

    fn copy_tracks_to_bridge(&mut self, tracks: &[CompiledTrack]) -> Result<(), GroupBusMixError> {
        let track_count = self.engine.plan().track_count();
        if tracks.len() != track_count {
            return Err(GroupBusMixError::TrackInputCountMismatch {
                provided: tracks.len(),
                expected: track_count,
            });
        }

        for buf in &mut self.bridge_track_l {
            buf.fill(0.0);
        }
        for buf in &mut self.bridge_track_r {
            buf.fill(0.0);
        }

        for track in tracks {
            let slot = self
                .engine
                .plan()
                .track_index(track.id)
                .ok_or(GroupBusMixError::TrackNotFound { track_id: track.id })?;
            let out_idx = track.output_buffer_idx;
            let src_l = &track.scratch_l[out_idx];
            let src_r = &track.scratch_r[out_idx];
            self.bridge_track_l[slot].copy_from_slice(src_l);
            self.bridge_track_r[slot].copy_from_slice(src_r);
        }
        Ok(())
    }

    pub fn render_kernel_block_through_group_buses(
        &mut self,
        kernel: &mut RenderKernel,
        render_plan: &mut CompiledRenderPlan,
        is_playing: bool,
        events: &[KernelEvent],
        out: &mut BlockOutput,
    ) -> Result<(), GroupBusMixError> {
        let mut kernel_scratch = BlockOutput::zeroed();
        kernel.process_block(render_plan, is_playing, events, &mut kernel_scratch);
        self.mix_block_from_render_plan(render_plan, out)
    }

    pub fn render_offline(
        &mut self,
        track_inputs: &[(&[f32], &[f32])],
        total_frames: usize,
    ) -> Result<GroupBusOfflineRenderOutput, GroupBusMixError> {
        self.engine.render_offline(track_inputs, total_frames)
    }

    pub fn set_bus_gain_pan(
        &mut self,
        bus_id: BusId,
        gain_db: f64,
        pan: f64,
    ) -> Result<(), GroupBusMixError> {
        self.engine.set_bus_gain_pan(bus_id, gain_db, pan)
    }

    pub fn set_bus_mute(&mut self, bus_id: BusId, mute: bool) -> Result<(), GroupBusMixError> {
        self.engine.set_bus_mute(bus_id, mute)
    }

    pub fn set_bus_solo(&mut self, bus_id: BusId, solo: bool) -> Result<(), GroupBusMixError> {
        self.engine.set_bus_solo(bus_id, solo)
    }

    pub fn set_track_gain_pan(
        &mut self,
        track_id: TrackId,
        gain_db: f64,
        pan: f64,
    ) -> Result<(), GroupBusMixError> {
        self.engine.set_track_gain_pan(track_id, gain_db, pan)
    }

    pub fn set_track_mute(
        &mut self,
        track_id: TrackId,
        mute: bool,
    ) -> Result<(), GroupBusMixError> {
        self.engine.set_track_mute(track_id, mute)
    }

    pub fn set_track_solo(
        &mut self,
        track_id: TrackId,
        solo: bool,
    ) -> Result<(), GroupBusMixError> {
        self.engine.set_track_solo(track_id, solo)
    }

    pub fn bus_meters(&self) -> impl Iterator<Item = ChannelBlockMeter> + '_ {
        self.engine.bus_meters()
    }

    pub fn track_meters(&self) -> impl Iterator<Item = ChannelBlockMeter> + '_ {
        self.engine.track_meters()
    }

    pub const fn master_meter(&self) -> ChannelBlockMeter {
        self.engine.master_meter()
    }

    pub fn bus_post_stereo(
        &self,
        bus_id: BusId,
    ) -> Option<(&[f64; BLOCK_FRAMES], &[f64; BLOCK_FRAMES])> {
        self.engine.bus_post_stereo(bus_id)
    }

    fn process_bridge_buffers(&mut self, out: &mut BlockOutput) -> Result<(), GroupBusMixError> {
        self.engine
            .process_block_fixed_f64(&self.bridge_track_l, &self.bridge_track_r, out)
    }
}
