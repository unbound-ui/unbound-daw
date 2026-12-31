use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_daw_core::freeze::StemTelemetryReport;
use unbound_daw_core::id::{BusId, TrackId};

use crate::BLOCK_FRAMES;
use crate::kernel::BlockOutput;
use crate::nodes::{SoftLimiter, SoftLimiterParams, db_to_linear};
use crate::plan::{ChannelBlockMeter, MasterDcBlocker, equal_power_pan_gains};
use crate::simd_kernels::{
    BlockGainRamp, BranchlessBlockSmoother, SIMD_LANE_WIDTH, fill_ramp_buffer, mix_add_stereo_ramp,
};
use crate::telemetry::analyze_stereo_slices_detailed;

use super::plan::{
    CompiledGroupBusPlan, GroupBusMixError, MAX_GROUP_BUS_GAIN_DB, MIN_GROUP_BUS_GAIN_DB,
};

#[derive(Debug, Clone)]
struct StereoDelayLine {
    delay_samples: usize,
    left: Vec<f64>,
    right: Vec<f64>,
    write_pos: usize,
}

impl StereoDelayLine {
    fn new(delay_samples: usize) -> Self {
        if delay_samples == 0 {
            return Self {
                delay_samples: 0,
                left: Vec::new(),
                right: Vec::new(),
                write_pos: 0,
            };
        }
        Self {
            delay_samples,
            left: vec![0.0; delay_samples],
            right: vec![0.0; delay_samples],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.write_pos = 0;
    }

    #[inline]
    fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        if self.delay_samples == 0 {
            return (in_l, in_r);
        }
        let idx = self.write_pos;
        let out_l = self.left[idx];
        let out_r = self.right[idx];
        self.left[idx] = in_l;
        self.right[idx] = in_r;
        let next = idx + 1;
        self.write_pos = if next == self.delay_samples { 0 } else { next };
        (out_l, out_r)
    }
}

#[derive(Debug, Clone)]
struct TrackMixRuntime {
    id: TrackId,
    target_bus_idx: Option<usize>,
    gain_db: f64,
    pan: f64,
    mute: bool,
    solo: bool,
    audible: bool,
    gain_smoother: BranchlessBlockSmoother,
    pan_l_smoother: BranchlessBlockSmoother,
    pan_r_smoother: BranchlessBlockSmoother,
    audibility_smoother: BranchlessBlockSmoother,
    delay_line: StereoDelayLine,
    post_l: [f64; BLOCK_FRAMES],
    post_r: [f64; BLOCK_FRAMES],
    meter: ChannelBlockMeter,
}

#[derive(Debug, Clone)]
struct BusMixRuntime {
    id: BusId,
    parent_bus_idx: Option<usize>,
    topo_level: u32,
    gain_db: f64,
    pan: f64,
    mute: bool,
    solo: bool,
    audible: bool,
    compensation_delay_samples: usize,
    cumulative_latency_samples: usize,
    gain_smoother: BranchlessBlockSmoother,
    pan_l_smoother: BranchlessBlockSmoother,
    pan_r_smoother: BranchlessBlockSmoother,
    audibility_smoother: BranchlessBlockSmoother,
    delay_line: StereoDelayLine,
    input_l: [f64; BLOCK_FRAMES],
    input_r: [f64; BLOCK_FRAMES],
    post_l: [f64; BLOCK_FRAMES],
    post_r: [f64; BLOCK_FRAMES],
    meter: ChannelBlockMeter,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GroupBusStemTelemetry {
    pub bus_id: BusId,
    pub parent_bus_id: Option<BusId>,
    pub topo_level: u32,
    pub rms_dbfs: f32,
    pub lufs_integrated: f32,
    pub true_peak_dbtp: f32,
    pub peak_linear: f32,
    pub compensation_delay_samples: usize,
    pub cumulative_latency_samples: usize,
    pub clipped: bool,
}

impl GroupBusStemTelemetry {
    pub fn to_stem_telemetry_report(
        &self,
        synthetic_track_id: TrackId,
        active_dsp_nodes: u32,
        estimated_cpu_saving_ratio: f32,
        freeze_recommended: bool,
    ) -> StemTelemetryReport {
        StemTelemetryReport {
            track_id: synthetic_track_id,
            rms_dbfs: self.rms_dbfs,
            lufs_integrated: self.lufs_integrated,
            true_peak_dbtp: self.true_peak_dbtp,
            active_dsp_nodes,
            estimated_cpu_saving_ratio,
            freeze_recommended,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupBusOfflineRenderOutput {
    pub master_left: Vec<f32>,
    pub master_right: Vec<f32>,
    pub bus_stems: BTreeMap<BusId, (Vec<f32>, Vec<f32>)>,
    pub bus_telemetry: Vec<GroupBusStemTelemetry>,
    pub total_master_latency_samples: usize,
}

#[derive(Debug, Clone)]
pub struct GroupBusMixEngine {
    plan: CompiledGroupBusPlan,
    tracks: Vec<TrackMixRuntime>,
    buses: Vec<BusMixRuntime>,
    scratch_bus_solo_ancestor: Vec<bool>,
    scratch_bus_solo_descendant: Vec<bool>,
    master_l: [f64; BLOCK_FRAMES],
    master_r: [f64; BLOCK_FRAMES],
    dc_blocker: MasterDcBlocker,
    safety_limiter: SoftLimiter,
    master_meter: ChannelBlockMeter,
}

impl GroupBusMixEngine {
    pub fn new(plan: CompiledGroupBusPlan) -> Self {
        let cfg = plan.config();
        let sr_hz = f64::from(cfg.sample_rate.get());
        let tau_ms = cfg.smoothing_tau_ms;

        let mut tracks = Vec::with_capacity(plan.tracks().len());
        for compiled_track in plan.tracks() {
            let spec = compiled_track.spec;
            let gain_lin = db_to_linear(
                spec.gain_db
                    .clamp(MIN_GROUP_BUS_GAIN_DB, MAX_GROUP_BUS_GAIN_DB),
            );
            let (pan_l, pan_r) = equal_power_pan_gains(spec.pan);
            tracks.push(TrackMixRuntime {
                id: spec.track_id,
                target_bus_idx: compiled_track.target_bus_idx,
                gain_db: spec.gain_db,
                pan: spec.pan,
                mute: spec.mute,
                solo: spec.solo,
                audible: !spec.mute,
                gain_smoother: BranchlessBlockSmoother::new(gain_lin, tau_ms, sr_hz),
                pan_l_smoother: BranchlessBlockSmoother::new(pan_l, tau_ms, sr_hz),
                pan_r_smoother: BranchlessBlockSmoother::new(pan_r, tau_ms, sr_hz),
                audibility_smoother: BranchlessBlockSmoother::new(
                    if spec.mute { 0.0 } else { 1.0 },
                    tau_ms,
                    sr_hz,
                ),
                delay_line: StereoDelayLine::new(compiled_track.compensation_delay_samples),
                post_l: [0.0; BLOCK_FRAMES],
                post_r: [0.0; BLOCK_FRAMES],
                meter: ChannelBlockMeter {
                    id: spec.track_id.get(),
                    ..ChannelBlockMeter::default()
                },
            });
        }

        let mut buses = Vec::with_capacity(plan.buses().len());
        for compiled_bus in plan.buses() {
            let spec = compiled_bus.spec;
            let gain_lin = db_to_linear(
                spec.gain_db
                    .clamp(MIN_GROUP_BUS_GAIN_DB, MAX_GROUP_BUS_GAIN_DB),
            );
            let (pan_l, pan_r) = equal_power_pan_gains(spec.pan);
            buses.push(BusMixRuntime {
                id: spec.bus_id,
                parent_bus_idx: compiled_bus.parent_bus_idx,
                topo_level: compiled_bus.topo_level,
                gain_db: spec.gain_db,
                pan: spec.pan,
                mute: spec.mute,
                solo: spec.solo,
                audible: !spec.mute,
                compensation_delay_samples: compiled_bus.compensation_delay_samples,
                cumulative_latency_samples: compiled_bus.cumulative_latency_samples,
                gain_smoother: BranchlessBlockSmoother::new(gain_lin, tau_ms, sr_hz),
                pan_l_smoother: BranchlessBlockSmoother::new(pan_l, tau_ms, sr_hz),
                pan_r_smoother: BranchlessBlockSmoother::new(pan_r, tau_ms, sr_hz),
                audibility_smoother: BranchlessBlockSmoother::new(
                    if spec.mute { 0.0 } else { 1.0 },
                    tau_ms,
                    sr_hz,
                ),
                delay_line: StereoDelayLine::new(compiled_bus.compensation_delay_samples),
                input_l: [0.0; BLOCK_FRAMES],
                input_r: [0.0; BLOCK_FRAMES],
                post_l: [0.0; BLOCK_FRAMES],
                post_r: [0.0; BLOCK_FRAMES],
                meter: ChannelBlockMeter {
                    id: spec.bus_id.get(),
                    ..ChannelBlockMeter::default()
                },
            });
        }

        let bus_count = buses.len();
        let mut engine = Self {
            plan,
            tracks,
            buses,
            scratch_bus_solo_ancestor: vec![false; bus_count],
            scratch_bus_solo_descendant: vec![false; bus_count],
            master_l: [0.0; BLOCK_FRAMES],
            master_r: [0.0; BLOCK_FRAMES],
            dc_blocker: MasterDcBlocker::new(cfg.sample_rate),
            safety_limiter: SoftLimiter::with_ceiling_and_sample_rate(
                SoftLimiterParams {
                    threshold_db: -0.5,
                    drive_db: 0.0,
                    output_gain_db: 0.0,
                },
                0.995,
                sr_hz,
            ),
            master_meter: ChannelBlockMeter::default(),
        };
        engine.recompute_audibility_in_place(true);
        engine
    }

    pub const fn plan(&self) -> &CompiledGroupBusPlan {
        &self.plan
    }

    pub fn reset(&mut self) {
        let cfg = self.plan.config();
        let sr_hz = f64::from(cfg.sample_rate.get());
        for track in &mut self.tracks {
            let gain_lin = db_to_linear(
                track
                    .gain_db
                    .clamp(MIN_GROUP_BUS_GAIN_DB, MAX_GROUP_BUS_GAIN_DB),
            );
            let (pan_l, pan_r) = equal_power_pan_gains(track.pan);
            track.gain_smoother.reset(gain_lin);
            track.pan_l_smoother.reset(pan_l);
            track.pan_r_smoother.reset(pan_r);
            track.delay_line.reset();
            track.post_l.fill(0.0);
            track.post_r.fill(0.0);
            track.meter = ChannelBlockMeter {
                id: track.id.get(),
                ..ChannelBlockMeter::default()
            };
        }
        for bus in &mut self.buses {
            let gain_lin = db_to_linear(
                bus.gain_db
                    .clamp(MIN_GROUP_BUS_GAIN_DB, MAX_GROUP_BUS_GAIN_DB),
            );
            let (pan_l, pan_r) = equal_power_pan_gains(bus.pan);
            bus.gain_smoother.reset(gain_lin);
            bus.pan_l_smoother.reset(pan_l);
            bus.pan_r_smoother.reset(pan_r);
            bus.delay_line.reset();
            bus.input_l.fill(0.0);
            bus.input_r.fill(0.0);
            bus.post_l.fill(0.0);
            bus.post_r.fill(0.0);
            bus.meter = ChannelBlockMeter {
                id: bus.id.get(),
                ..ChannelBlockMeter::default()
            };
        }
        self.master_l.fill(0.0);
        self.master_r.fill(0.0);
        self.dc_blocker = MasterDcBlocker::new(cfg.sample_rate);
        self.safety_limiter = SoftLimiter::with_ceiling_and_sample_rate(
            SoftLimiterParams {
                threshold_db: -0.5,
                drive_db: 0.0,
                output_gain_db: 0.0,
            },
            0.995,
            sr_hz,
        );
        self.master_meter = ChannelBlockMeter::default();
        self.recompute_audibility_in_place(true);
    }

    pub fn set_bus_gain_pan(
        &mut self,
        bus_id: BusId,
        gain_db: f64,
        pan: f64,
    ) -> Result<(), GroupBusMixError> {
        if !gain_db.is_finite() {
            return Err(GroupBusMixError::InvalidGainDb { gain_db });
        }
        if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
            return Err(GroupBusMixError::InvalidPan { pan });
        }
        let idx = self
            .plan
            .bus_index(bus_id)
            .ok_or(GroupBusMixError::BusNotFound { bus_id })?;
        let bus = &mut self.buses[idx];
        bus.gain_db = gain_db;
        bus.pan = pan;
        let gain_lin = db_to_linear(gain_db.clamp(MIN_GROUP_BUS_GAIN_DB, MAX_GROUP_BUS_GAIN_DB));
        let (pan_l, pan_r) = equal_power_pan_gains(pan);
        bus.gain_smoother.set_target(gain_lin);
        bus.pan_l_smoother.set_target(pan_l);
        bus.pan_r_smoother.set_target(pan_r);
        Ok(())
    }

    pub fn set_bus_mute(&mut self, bus_id: BusId, mute: bool) -> Result<(), GroupBusMixError> {
        let idx = self
            .plan
            .bus_index(bus_id)
            .ok_or(GroupBusMixError::BusNotFound { bus_id })?;
        self.buses[idx].mute = mute;
        self.recompute_audibility_in_place(false);
        Ok(())
    }

    pub fn set_bus_solo(&mut self, bus_id: BusId, solo: bool) -> Result<(), GroupBusMixError> {
        let idx = self
            .plan
            .bus_index(bus_id)
            .ok_or(GroupBusMixError::BusNotFound { bus_id })?;
        self.buses[idx].solo = solo;
        self.recompute_audibility_in_place(false);
        Ok(())
    }

    pub fn set_track_gain_pan(
        &mut self,
        track_id: TrackId,
        gain_db: f64,
        pan: f64,
    ) -> Result<(), GroupBusMixError> {
        if !gain_db.is_finite() {
            return Err(GroupBusMixError::InvalidGainDb { gain_db });
        }
        if !pan.is_finite() || !(-1.0..=1.0).contains(&pan) {
            return Err(GroupBusMixError::InvalidPan { pan });
        }
        let idx = self
            .plan
            .track_index(track_id)
            .ok_or(GroupBusMixError::TrackNotFound { track_id })?;
        let track = &mut self.tracks[idx];
        track.gain_db = gain_db;
        track.pan = pan;
        let gain_lin = db_to_linear(gain_db.clamp(MIN_GROUP_BUS_GAIN_DB, MAX_GROUP_BUS_GAIN_DB));
        let (pan_l, pan_r) = equal_power_pan_gains(pan);
        track.gain_smoother.set_target(gain_lin);
        track.pan_l_smoother.set_target(pan_l);
        track.pan_r_smoother.set_target(pan_r);
        Ok(())
    }

    pub fn set_track_mute(
        &mut self,
        track_id: TrackId,
        mute: bool,
    ) -> Result<(), GroupBusMixError> {
        let idx = self
            .plan
            .track_index(track_id)
            .ok_or(GroupBusMixError::TrackNotFound { track_id })?;
        self.tracks[idx].mute = mute;
        self.recompute_audibility_in_place(false);
        Ok(())
    }

    pub fn set_track_solo(
        &mut self,
        track_id: TrackId,
        solo: bool,
    ) -> Result<(), GroupBusMixError> {
        let idx = self
            .plan
            .track_index(track_id)
            .ok_or(GroupBusMixError::TrackNotFound { track_id })?;
        self.tracks[idx].solo = solo;
        self.recompute_audibility_in_place(false);
        Ok(())
    }

    pub fn bus_audible(&self, bus_id: BusId) -> Option<bool> {
        self.plan
            .bus_index(bus_id)
            .map(|idx| self.buses[idx].audible)
    }

    pub fn track_audible(&self, track_id: TrackId) -> Option<bool> {
        self.plan
            .track_index(track_id)
            .map(|idx| self.tracks[idx].audible)
    }

    pub fn bus_meters(&self) -> impl Iterator<Item = ChannelBlockMeter> + '_ {
        self.buses.iter().map(|b| b.meter)
    }

    pub fn track_meters(&self) -> impl Iterator<Item = ChannelBlockMeter> + '_ {
        self.tracks.iter().map(|t| t.meter)
    }

    pub const fn master_meter(&self) -> ChannelBlockMeter {
        self.master_meter
    }

    pub fn bus_post_stereo(
        &self,
        bus_id: BusId,
    ) -> Option<(&[f64; BLOCK_FRAMES], &[f64; BLOCK_FRAMES])> {
        self.plan
            .bus_index(bus_id)
            .map(|idx| (&self.buses[idx].post_l, &self.buses[idx].post_r))
    }

    pub fn process_block(
        &mut self,
        track_inputs: &[(&[f32], &[f32])],
        out: &mut BlockOutput,
    ) -> Result<(), GroupBusMixError> {
        self.process_block_with_bus_fx(track_inputs, out, |_bus_id, _l, _r| {})
    }

    pub fn process_block_fixed(
        &mut self,
        track_lefts: &[[f32; BLOCK_FRAMES]],
        track_rights: &[[f32; BLOCK_FRAMES]],
        out: &mut BlockOutput,
    ) -> Result<(), GroupBusMixError> {
        if track_lefts.len() != self.tracks.len() || track_rights.len() != self.tracks.len() {
            return Err(GroupBusMixError::TrackInputCountMismatch {
                provided: track_lefts.len().min(track_rights.len()),
                expected: self.tracks.len(),
            });
        }

        for bus in &mut self.buses {
            bus.input_l.fill(0.0);
            bus.input_r.fill(0.0);
        }
        self.master_l.fill(0.0);
        self.master_r.fill(0.0);

        for track_idx in 0..self.tracks.len() {
            let in_l = &track_lefts[track_idx];
            let in_r = &track_rights[track_idx];
            let track = &mut self.tracks[track_idx];
            apply_track_gain_pan_audibility(
                in_l,
                in_r,
                &mut track.post_l,
                &mut track.post_r,
                &mut track.gain_smoother,
                &mut track.pan_l_smoother,
                &mut track.pan_r_smoother,
                &mut track.audibility_smoother,
            );
            track.meter = measure_block_meter(track.id.get(), &track.post_l, &track.post_r);

            match track.target_bus_idx {
                Some(bus_idx) => {
                    let target_bus = &mut self.buses[bus_idx];
                    mix_add_delayed_stereo(
                        &mut target_bus.input_l,
                        &mut target_bus.input_r,
                        &track.post_l,
                        &track.post_r,
                        &mut track.delay_line,
                    );
                }
                None => {
                    mix_add_delayed_stereo(
                        &mut self.master_l,
                        &mut self.master_r,
                        &track.post_l,
                        &track.post_r,
                        &mut track.delay_line,
                    );
                }
            }
        }

        self.mix_buses_and_finalize(out, |_bus_id, _l, _r| {});
        Ok(())
    }

    pub fn process_block_with_bus_fx<F>(
        &mut self,
        track_inputs: &[(&[f32], &[f32])],
        out: &mut BlockOutput,
        bus_fx: F,
    ) -> Result<(), GroupBusMixError>
    where
        F: FnMut(BusId, &mut [f64; BLOCK_FRAMES], &mut [f64; BLOCK_FRAMES]),
    {
        if track_inputs.len() != self.tracks.len() {
            return Err(GroupBusMixError::TrackInputCountMismatch {
                provided: track_inputs.len(),
                expected: self.tracks.len(),
            });
        }
        for (idx, &(left, right)) in track_inputs.iter().enumerate() {
            if left.len() != BLOCK_FRAMES || right.len() != BLOCK_FRAMES {
                return Err(GroupBusMixError::TrackSliceLengthMismatch {
                    track_id: self.tracks[idx].id,
                    left_len: left.len(),
                    right_len: right.len(),
                    expected_frames: BLOCK_FRAMES,
                });
            }
        }

        for bus in &mut self.buses {
            bus.input_l.fill(0.0);
            bus.input_r.fill(0.0);
        }
        self.master_l.fill(0.0);
        self.master_r.fill(0.0);

        for (track_idx, &(in_l, in_r)) in track_inputs.iter().enumerate() {
            let track = &mut self.tracks[track_idx];
            apply_track_gain_pan_audibility(
                in_l,
                in_r,
                &mut track.post_l,
                &mut track.post_r,
                &mut track.gain_smoother,
                &mut track.pan_l_smoother,
                &mut track.pan_r_smoother,
                &mut track.audibility_smoother,
            );
            track.meter = measure_block_meter(track.id.get(), &track.post_l, &track.post_r);

            match track.target_bus_idx {
                Some(bus_idx) => {
                    let target_bus = &mut self.buses[bus_idx];
                    mix_add_delayed_stereo(
                        &mut target_bus.input_l,
                        &mut target_bus.input_r,
                        &track.post_l,
                        &track.post_r,
                        &mut track.delay_line,
                    );
                }
                None => {
                    mix_add_delayed_stereo(
                        &mut self.master_l,
                        &mut self.master_r,
                        &track.post_l,
                        &track.post_r,
                        &mut track.delay_line,
                    );
                }
            }
        }

        self.mix_buses_and_finalize(out, bus_fx);
        Ok(())
    }

    fn mix_buses_and_finalize<F>(&mut self, out: &mut BlockOutput, mut bus_fx: F)
    where
        F: FnMut(BusId, &mut [f64; BLOCK_FRAMES], &mut [f64; BLOCK_FRAMES]),
    {
        let bus_count = self.buses.len();
        for idx in 0..bus_count {
            let (left_slice, right_slice) = self.buses.split_at_mut(idx + 1);
            let bus = &mut left_slice[idx];
            bus_fx(bus.id, &mut bus.input_l, &mut bus.input_r);

            apply_bus_gain_pan_audibility(
                &bus.input_l,
                &bus.input_r,
                &mut bus.post_l,
                &mut bus.post_r,
                &mut bus.gain_smoother,
                &mut bus.pan_l_smoother,
                &mut bus.pan_r_smoother,
                &mut bus.audibility_smoother,
            );
            bus.meter = measure_block_meter(bus.id.get(), &bus.post_l, &bus.post_r);

            match bus.parent_bus_idx {
                Some(parent_idx) if parent_idx > idx => {
                    let parent = &mut right_slice[parent_idx - idx - 1];
                    mix_add_delayed_stereo(
                        &mut parent.input_l,
                        &mut parent.input_r,
                        &bus.post_l,
                        &bus.post_r,
                        &mut bus.delay_line,
                    );
                }
                _ => {
                    mix_add_delayed_stereo(
                        &mut self.master_l,
                        &mut self.master_r,
                        &bus.post_l,
                        &bus.post_r,
                        &mut bus.delay_line,
                    );
                }
            }
        }

        let cfg = self.plan.config();
        if cfg.dc_block_enabled {
            self.dc_blocker
                .process_in_place(&mut self.master_l, &mut self.master_r);
        }

        if cfg.safety_limiter_enabled {
            let mut limited_l = [0.0_f64; BLOCK_FRAMES];
            let mut limited_r = [0.0_f64; BLOCK_FRAMES];
            self.safety_limiter.process_range(
                &self.master_l,
                &self.master_r,
                &mut limited_l,
                &mut limited_r,
                0,
                BLOCK_FRAMES,
            );
            self.master_l = limited_l;
            self.master_r = limited_r;
            let (ml_chunks, ml_rem) = self.master_l.as_chunks::<SIMD_LANE_WIDTH>();
            let (mr_chunks, mr_rem) = self.master_r.as_chunks::<SIMD_LANE_WIDTH>();
            let (ol_chunks, ol_rem) = out.left.as_chunks_mut::<SIMD_LANE_WIDTH>();
            let (or_chunks, or_rem) = out.right.as_chunks_mut::<SIMD_LANE_WIDTH>();
            for (((ml, mr), ol), or) in ml_chunks
                .iter()
                .zip(mr_chunks.iter())
                .zip(ol_chunks.iter_mut())
                .zip(or_chunks.iter_mut())
            {
                for lane in 0..SIMD_LANE_WIDTH {
                    ol[lane] = ml[lane] as f32;
                    or[lane] = mr[lane] as f32;
                }
            }
            for (((&ml, &mr), ol), or) in ml_rem
                .iter()
                .zip(mr_rem.iter())
                .zip(ol_rem.iter_mut())
                .zip(or_rem.iter_mut())
            {
                *ol = ml as f32;
                *or = mr as f32;
            }
        } else {
            let (ml_chunks, ml_rem) = self.master_l.as_chunks::<SIMD_LANE_WIDTH>();
            let (mr_chunks, mr_rem) = self.master_r.as_chunks::<SIMD_LANE_WIDTH>();
            let (ol_chunks, ol_rem) = out.left.as_chunks_mut::<SIMD_LANE_WIDTH>();
            let (or_chunks, or_rem) = out.right.as_chunks_mut::<SIMD_LANE_WIDTH>();
            for (((ml, mr), ol), or) in ml_chunks
                .iter()
                .zip(mr_chunks.iter())
                .zip(ol_chunks.iter_mut())
                .zip(or_chunks.iter_mut())
            {
                for lane in 0..SIMD_LANE_WIDTH {
                    ol[lane] = sanitize_sample(ml[lane]) as f32;
                    or[lane] = sanitize_sample(mr[lane]) as f32;
                }
            }
            for (((&ml, &mr), ol), or) in ml_rem
                .iter()
                .zip(mr_rem.iter())
                .zip(ol_rem.iter_mut())
                .zip(or_rem.iter_mut())
            {
                *ol = sanitize_sample(ml) as f32;
                *or = sanitize_sample(mr) as f32;
            }
        }

        self.master_meter = measure_block_meter(0, &self.master_l, &self.master_r);
    }

    pub fn render_offline(
        &mut self,
        track_inputs: &[(&[f32], &[f32])],
        total_frames: usize,
    ) -> Result<GroupBusOfflineRenderOutput, GroupBusMixError> {
        self.render_offline_with_bus_fx(track_inputs, total_frames, |_bus_id, _l, _r| {})
    }

    pub fn render_offline_with_bus_fx<F>(
        &mut self,
        track_inputs: &[(&[f32], &[f32])],
        total_frames: usize,
        mut bus_fx: F,
    ) -> Result<GroupBusOfflineRenderOutput, GroupBusMixError>
    where
        F: FnMut(BusId, &mut [f64; BLOCK_FRAMES], &mut [f64; BLOCK_FRAMES]),
    {
        if track_inputs.len() != self.tracks.len() {
            return Err(GroupBusMixError::TrackInputCountMismatch {
                provided: track_inputs.len(),
                expected: self.tracks.len(),
            });
        }
        for (idx, &(left, right)) in track_inputs.iter().enumerate() {
            if left.len() < total_frames || right.len() < total_frames {
                return Err(GroupBusMixError::TrackSliceLengthMismatch {
                    track_id: self.tracks[idx].id,
                    left_len: left.len(),
                    right_len: right.len(),
                    expected_frames: total_frames,
                });
            }
        }

        let mut master_left = Vec::with_capacity(total_frames);
        let mut master_right = Vec::with_capacity(total_frames);
        let mut bus_stems: BTreeMap<BusId, (Vec<f32>, Vec<f32>)> = BTreeMap::new();
        for bus in &self.buses {
            bus_stems.insert(
                bus.id,
                (
                    Vec::with_capacity(total_frames),
                    Vec::with_capacity(total_frames),
                ),
            );
        }

        let mut padded_l = vec![[0.0_f32; BLOCK_FRAMES]; self.tracks.len()];
        let mut padded_r = vec![[0.0_f32; BLOCK_FRAMES]; self.tracks.len()];
        let mut block_out = BlockOutput::zeroed();
        let mut rendered = 0usize;

        while rendered < total_frames {
            let take = (total_frames - rendered).min(BLOCK_FRAMES);
            for (t_idx, &(src_l, src_r)) in track_inputs.iter().enumerate() {
                padded_l[t_idx].fill(0.0);
                padded_r[t_idx].fill(0.0);
                padded_l[t_idx][..take].copy_from_slice(&src_l[rendered..rendered + take]);
                padded_r[t_idx][..take].copy_from_slice(&src_r[rendered..rendered + take]);
            }

            let slice_refs: Vec<(&[f32], &[f32])> = padded_l
                .iter()
                .zip(padded_r.iter())
                .map(|(l, r)| (&l[..], &r[..]))
                .collect();

            self.process_block_with_bus_fx(&slice_refs, &mut block_out, &mut bus_fx)?;

            master_left.extend_from_slice(&block_out.left[..take]);
            master_right.extend_from_slice(&block_out.right[..take]);

            for bus in &self.buses {
                if let Some((stem_l, stem_r)) = bus_stems.get_mut(&bus.id) {
                    stem_l.extend(bus.post_l[..take].iter().map(|&v| v as f32));
                    stem_r.extend(bus.post_r[..take].iter().map(|&v| v as f32));
                }
            }
            rendered += take;
        }

        let sample_rate = self.plan.config().sample_rate;
        let mut bus_telemetry = Vec::with_capacity(self.buses.len());
        for (idx, bus) in self.buses.iter().enumerate() {
            let parent_bus_id = self.plan.buses()[idx].spec.parent_bus_id;
            let (stem_l, stem_r) = bus_stems
                .get(&bus.id)
                .map_or((&[][..], &[][..]), |(l, r)| (l.as_slice(), r.as_slice()));
            let detailed = analyze_stereo_slices_detailed(stem_l, stem_r, sample_rate);
            let peak_linear = stem_l
                .iter()
                .chain(stem_r.iter())
                .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
            bus_telemetry.push(GroupBusStemTelemetry {
                bus_id: bus.id,
                parent_bus_id,
                topo_level: bus.topo_level,
                rms_dbfs: detailed.core.rms_dbfs as f32,
                lufs_integrated: detailed.integrated_lufs as f32,
                true_peak_dbtp: detailed.true_peak_dbtp as f32,
                peak_linear,
                compensation_delay_samples: bus.compensation_delay_samples,
                cumulative_latency_samples: bus.cumulative_latency_samples,
                clipped: peak_linear > 1.0,
            });
        }

        Ok(GroupBusOfflineRenderOutput {
            master_left,
            master_right,
            bus_stems,
            bus_telemetry,
            total_master_latency_samples: self.plan.total_master_latency_samples(),
        })
    }

    fn recompute_audibility_in_place(&mut self, immediate: bool) {
        let any_solo = self.tracks.iter().any(|t| t.solo) || self.buses.iter().any(|b| b.solo);

        if !any_solo {
            for track in &mut self.tracks {
                track.audible = !track.mute;
                apply_audibility_target(&mut track.audibility_smoother, track.audible, immediate);
            }
            for bus in &mut self.buses {
                bus.audible = !bus.mute;
                apply_audibility_target(&mut bus.audibility_smoother, bus.audible, immediate);
            }
            return;
        }

        self.scratch_bus_solo_ancestor.fill(false);
        self.scratch_bus_solo_descendant.fill(false);

        for idx in (0..self.buses.len()).rev() {
            let parent_solo_inherited = self.buses[idx]
                .parent_bus_idx
                .is_some_and(|parent_idx| self.scratch_bus_solo_ancestor[parent_idx]);
            let self_solo_active = self.buses[idx].solo && !self.buses[idx].mute;
            self.scratch_bus_solo_ancestor[idx] =
                !self.buses[idx].mute && (self_solo_active || parent_solo_inherited);
        }

        for track in &mut self.tracks {
            let inherited_from_bus = track
                .target_bus_idx
                .is_some_and(|bus_idx| self.scratch_bus_solo_ancestor[bus_idx]);
            track.audible = !track.mute && (track.solo || inherited_from_bus);
            apply_audibility_target(&mut track.audibility_smoother, track.audible, immediate);
            if track.audible
                && let Some(bus_idx) = track.target_bus_idx
            {
                self.scratch_bus_solo_descendant[bus_idx] = true;
            }
        }

        for idx in 0..self.buses.len() {
            let self_or_child =
                self.scratch_bus_solo_ancestor[idx] || self.scratch_bus_solo_descendant[idx];
            let audible = !self.buses[idx].mute && self_or_child;
            self.buses[idx].audible = audible;
            apply_audibility_target(&mut self.buses[idx].audibility_smoother, audible, immediate);
            if audible && let Some(parent_idx) = self.buses[idx].parent_bus_idx {
                self.scratch_bus_solo_descendant[parent_idx] = true;
            }
        }
    }
}

#[inline]
#[expect(clippy::too_many_arguments)]
fn apply_track_gain_pan_audibility(
    in_l: &[f32],
    in_r: &[f32],
    out_l: &mut [f64; BLOCK_FRAMES],
    out_r: &mut [f64; BLOCK_FRAMES],
    gain_smoother: &mut BranchlessBlockSmoother,
    pan_l_smoother: &mut BranchlessBlockSmoother,
    pan_r_smoother: &mut BranchlessBlockSmoother,
    audibility_smoother: &mut BranchlessBlockSmoother,
) {
    let gain_ramp = gain_smoother.advance_block(BLOCK_FRAMES);
    let pan_l_ramp = pan_l_smoother.advance_block(BLOCK_FRAMES);
    let pan_r_ramp = pan_r_smoother.advance_block(BLOCK_FRAMES);
    let aud_ramp = audibility_smoother.advance_block(BLOCK_FRAMES);

    let (il_chunks, il_rem) = in_l.as_chunks::<SIMD_LANE_WIDTH>();
    let (ir_chunks, ir_rem) = in_r.as_chunks::<SIMD_LANE_WIDTH>();
    let (ol_chunks, ol_rem) = out_l.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (or_chunks, or_rem) = out_r.as_chunks_mut::<SIMD_LANE_WIDTH>();

    if let (
        BlockGainRamp::Constant(g),
        BlockGainRamp::Constant(pl),
        BlockGainRamp::Constant(pr),
        BlockGainRamp::Constant(aud),
    ) = (gain_ramp, pan_l_ramp, pan_r_ramp, aud_ramp)
    {
        let scale_l = g * pl * aud;
        let scale_r = g * pr * aud;
        for (((il, ir), ol), or) in il_chunks
            .iter()
            .zip(ir_chunks.iter())
            .zip(ol_chunks.iter_mut())
            .zip(or_chunks.iter_mut())
        {
            for lane in 0..SIMD_LANE_WIDTH {
                ol[lane] = sanitize_sample(f64::from(il[lane])) * scale_l;
                or[lane] = sanitize_sample(f64::from(ir[lane])) * scale_r;
            }
        }
        for (((&il, &ir), ol), or) in il_rem
            .iter()
            .zip(ir_rem.iter())
            .zip(ol_rem.iter_mut())
            .zip(or_rem.iter_mut())
        {
            *ol = sanitize_sample(f64::from(il)) * scale_l;
            *or = sanitize_sample(f64::from(ir)) * scale_r;
        }
        return;
    }

    let mut gain_buf = [0.0_f64; BLOCK_FRAMES];
    let mut pan_l_buf = [0.0_f64; BLOCK_FRAMES];
    let mut pan_r_buf = [0.0_f64; BLOCK_FRAMES];
    let mut aud_buf = [0.0_f64; BLOCK_FRAMES];
    fill_ramp_buffer(&mut gain_buf, gain_ramp);
    fill_ramp_buffer(&mut pan_l_buf, pan_l_ramp);
    fill_ramp_buffer(&mut pan_r_buf, pan_r_ramp);
    fill_ramp_buffer(&mut aud_buf, aud_ramp);

    let (g_chunks, g_rem) = gain_buf.as_chunks::<SIMD_LANE_WIDTH>();
    let (pl_chunks, pl_rem) = pan_l_buf.as_chunks::<SIMD_LANE_WIDTH>();
    let (pr_chunks, pr_rem) = pan_r_buf.as_chunks::<SIMD_LANE_WIDTH>();
    let (a_chunks, a_rem) = aud_buf.as_chunks::<SIMD_LANE_WIDTH>();

    for (((((((il, ir), ol), or), g), pl), pr), a) in il_chunks
        .iter()
        .zip(ir_chunks.iter())
        .zip(ol_chunks.iter_mut())
        .zip(or_chunks.iter_mut())
        .zip(g_chunks.iter())
        .zip(pl_chunks.iter())
        .zip(pr_chunks.iter())
        .zip(a_chunks.iter())
    {
        for lane in 0..SIMD_LANE_WIDTH {
            let ga = g[lane] * a[lane];
            ol[lane] = sanitize_sample(f64::from(il[lane])) * ga * pl[lane];
            or[lane] = sanitize_sample(f64::from(ir[lane])) * ga * pr[lane];
        }
    }
    for (((((((&il, &ir), ol), or), &g), &pl), &pr), &a) in il_rem
        .iter()
        .zip(ir_rem.iter())
        .zip(ol_rem.iter_mut())
        .zip(or_rem.iter_mut())
        .zip(g_rem.iter())
        .zip(pl_rem.iter())
        .zip(pr_rem.iter())
        .zip(a_rem.iter())
    {
        let ga = g * a;
        *ol = sanitize_sample(f64::from(il)) * ga * pl;
        *or = sanitize_sample(f64::from(ir)) * ga * pr;
    }
}

#[inline]
#[expect(clippy::too_many_arguments)]
fn apply_bus_gain_pan_audibility(
    in_l: &[f64; BLOCK_FRAMES],
    in_r: &[f64; BLOCK_FRAMES],
    out_l: &mut [f64; BLOCK_FRAMES],
    out_r: &mut [f64; BLOCK_FRAMES],
    gain_smoother: &mut BranchlessBlockSmoother,
    pan_l_smoother: &mut BranchlessBlockSmoother,
    pan_r_smoother: &mut BranchlessBlockSmoother,
    audibility_smoother: &mut BranchlessBlockSmoother,
) {
    let gain_ramp = gain_smoother.advance_block(BLOCK_FRAMES);
    let pan_l_ramp = pan_l_smoother.advance_block(BLOCK_FRAMES);
    let pan_r_ramp = pan_r_smoother.advance_block(BLOCK_FRAMES);
    let aud_ramp = audibility_smoother.advance_block(BLOCK_FRAMES);

    let (il_chunks, il_rem) = in_l.as_chunks::<SIMD_LANE_WIDTH>();
    let (ir_chunks, ir_rem) = in_r.as_chunks::<SIMD_LANE_WIDTH>();
    let (ol_chunks, ol_rem) = out_l.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (or_chunks, or_rem) = out_r.as_chunks_mut::<SIMD_LANE_WIDTH>();

    if let (
        BlockGainRamp::Constant(g),
        BlockGainRamp::Constant(pl),
        BlockGainRamp::Constant(pr),
        BlockGainRamp::Constant(aud),
    ) = (gain_ramp, pan_l_ramp, pan_r_ramp, aud_ramp)
    {
        let scale_l = g * pl * aud;
        let scale_r = g * pr * aud;
        for (((il, ir), ol), or) in il_chunks
            .iter()
            .zip(ir_chunks.iter())
            .zip(ol_chunks.iter_mut())
            .zip(or_chunks.iter_mut())
        {
            for lane in 0..SIMD_LANE_WIDTH {
                ol[lane] = sanitize_sample(il[lane]) * scale_l;
                or[lane] = sanitize_sample(ir[lane]) * scale_r;
            }
        }
        for (((&il, &ir), ol), or) in il_rem
            .iter()
            .zip(ir_rem.iter())
            .zip(ol_rem.iter_mut())
            .zip(or_rem.iter_mut())
        {
            *ol = sanitize_sample(il) * scale_l;
            *or = sanitize_sample(ir) * scale_r;
        }
        return;
    }

    let mut gain_buf = [0.0_f64; BLOCK_FRAMES];
    let mut pan_l_buf = [0.0_f64; BLOCK_FRAMES];
    let mut pan_r_buf = [0.0_f64; BLOCK_FRAMES];
    let mut aud_buf = [0.0_f64; BLOCK_FRAMES];
    fill_ramp_buffer(&mut gain_buf, gain_ramp);
    fill_ramp_buffer(&mut pan_l_buf, pan_l_ramp);
    fill_ramp_buffer(&mut pan_r_buf, pan_r_ramp);
    fill_ramp_buffer(&mut aud_buf, aud_ramp);

    let (g_chunks, g_rem) = gain_buf.as_chunks::<SIMD_LANE_WIDTH>();
    let (pl_chunks, pl_rem) = pan_l_buf.as_chunks::<SIMD_LANE_WIDTH>();
    let (pr_chunks, pr_rem) = pan_r_buf.as_chunks::<SIMD_LANE_WIDTH>();
    let (a_chunks, a_rem) = aud_buf.as_chunks::<SIMD_LANE_WIDTH>();

    for (((((((il, ir), ol), or), g), pl), pr), a) in il_chunks
        .iter()
        .zip(ir_chunks.iter())
        .zip(ol_chunks.iter_mut())
        .zip(or_chunks.iter_mut())
        .zip(g_chunks.iter())
        .zip(pl_chunks.iter())
        .zip(pr_chunks.iter())
        .zip(a_chunks.iter())
    {
        for lane in 0..SIMD_LANE_WIDTH {
            let ga = g[lane] * a[lane];
            ol[lane] = sanitize_sample(il[lane]) * ga * pl[lane];
            or[lane] = sanitize_sample(ir[lane]) * ga * pr[lane];
        }
    }
    for (((((((&il, &ir), ol), or), &g), &pl), &pr), &a) in il_rem
        .iter()
        .zip(ir_rem.iter())
        .zip(ol_rem.iter_mut())
        .zip(or_rem.iter_mut())
        .zip(g_rem.iter())
        .zip(pl_rem.iter())
        .zip(pr_rem.iter())
        .zip(a_rem.iter())
    {
        let ga = g * a;
        *ol = sanitize_sample(il) * ga * pl;
        *or = sanitize_sample(ir) * ga * pr;
    }
}

#[inline]
fn mix_add_delayed_stereo(
    dst_l: &mut [f64; BLOCK_FRAMES],
    dst_r: &mut [f64; BLOCK_FRAMES],
    src_l: &[f64; BLOCK_FRAMES],
    src_r: &[f64; BLOCK_FRAMES],
    delay_line: &mut StereoDelayLine,
) {
    if delay_line.delay_samples == 0 {
        mix_add_stereo_ramp(
            dst_l,
            dst_r,
            src_l,
            src_r,
            BlockGainRamp::Constant(1.0),
            BlockGainRamp::Constant(1.0),
        );
        return;
    }
    for i in 0..BLOCK_FRAMES {
        let (dl, dr) = delay_line.process_sample(src_l[i], src_r[i]);
        dst_l[i] += dl;
        dst_r[i] += dr;
    }
}

#[inline]
fn apply_audibility_target(smoother: &mut BranchlessBlockSmoother, audible: bool, immediate: bool) {
    let target = if audible { 1.0 } else { 0.0 };
    if immediate {
        smoother.reset(target);
    } else {
        smoother.set_target(target);
    }
}

#[inline]
fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn measure_block_meter(
    id: u64,
    left: &[f64; BLOCK_FRAMES],
    right: &[f64; BLOCK_FRAMES],
) -> ChannelBlockMeter {
    let mut peak_l = 0.0_f64;
    let mut peak_r = 0.0_f64;
    let mut sum_sq_l = 0.0_f64;
    let mut sum_sq_r = 0.0_f64;
    for i in 0..BLOCK_FRAMES {
        let l = left[i].abs();
        let r = right[i].abs();
        peak_l = peak_l.max(l);
        peak_r = peak_r.max(r);
        sum_sq_l += l * l;
        sum_sq_r += r * r;
    }
    let inv_n = 1.0 / (BLOCK_FRAMES as f64);
    ChannelBlockMeter {
        id,
        peak_l: peak_l as f32,
        peak_r: peak_r as f32,
        rms_l: (sum_sq_l * inv_n).sqrt() as f32,
        rms_r: (sum_sq_r * inv_n).sqrt() as f32,
        clipped: peak_l > 1.0 || peak_r > 1.0,
    }
}
